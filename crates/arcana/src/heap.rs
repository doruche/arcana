//! A non-moving, precisely traced heap of computations and environments.
//! All recursion goes through table indices, including during destruction.

mod collect;
mod table;

pub use collect::CollectionPolicy;
pub(crate) use collect::{Marker, Trace};
use table::Table;

use std::collections::HashMap;
use std::fmt;
use std::num::NonZeroUsize;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use arcana_ir::{BindingId, BindingKind, ExprId, ExprKind};

use crate::units::{Site, UnitId, Units};
use crate::value::Data;
use crate::{Arcanum, Error, Identity, List, Number, Record, Statistics};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Owner(u64);

/// An opaque handle to a computation in one [`crate::Evaluation`].
/// Copying it preserves sharing. Handles have no language equality.
#[derive(Clone, Copy)]
pub struct Value {
    owner: Owner,
    location: Location,
}

#[derive(Clone, Copy)]
enum Location {
    Cell(usize),
    Element(NonZeroUsize, usize),
}

/// An index into the evaluation's table of deferred generators.
/// The handle alone suffices to obtain an element without touching the heap.
#[derive(Clone, Copy)]
pub(crate) struct GeneratorId {
    owner: Owner,
    slot: NonZeroUsize,
}

impl GeneratorId {
    pub fn element(self, index: usize) -> Value {
        Value {
            owner: self.owner,
            location: Location::Element(self.slot, index),
        }
    }
}

impl fmt::Debug for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Value").finish_non_exhaustive()
    }
}

/// Opaque key for tracking a single record or list construction during traversal.
/// Aliases have the same key, even through different computations.
/// Independent constructions and distinct evaluations have different keys.
/// Arcana compares collections structurally, regardless of their keys.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct CollectionId {
    owner: Owner,
    serial: u64,
}

impl fmt::Debug for CollectionId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CollectionId").finish_non_exhaustive()
    }
}

#[derive(Clone, Copy)]
pub(crate) struct Env(Option<usize>);

struct Scope {
    parent: Env,
    bindings: HashMap<BindingId, Value>,
}

/// The same site can run in many dynamic scopes. Even identical thunks
/// can be delayed independently, so a thunk is never a cache key.
#[derive(Clone, Copy)]
pub(crate) struct Thunk {
    pub site: Site,
    pub env: Env,
}

impl Thunk {
    pub fn child(self, expr: ExprId) -> Self {
        Self {
            site: Site { expr, ..self.site },
            ..self
        }
    }
}

// Keep the origin even after memoization. A later cross-unit demand needs
// the same location information as the first one.
struct Cell {
    site: Site,
    state: State,
}

/// Enough information to produce a list element at any index. Inspecting
/// a list shape alone never builds entry records or rational numbers.
pub(crate) enum Generator {
    Calls { len: usize, function: Value },
    Entries(Record),
    CodePoints(Box<[char]>),
}

// An absent element is still suspended. Each requested index has its own
// cell, including when its computation fails or re-enters the generator.
struct Generated {
    site: Site,
    source: Generator,
    elements: HashMap<usize, usize>,
}

#[derive(Clone, Copy)]
enum Task {
    Expression(Env),
    Generate(Value, usize),
}

enum State {
    Suspended(Task),
    Evaluating(Task),
    Ready(Result<Data, Error>),
}

/// Only starting a suspended computation can produce an update.
/// The machine must complete or cancel the update exactly once.
pub(crate) struct Update(usize);

pub(crate) enum Demand {
    Start(Thunk, Update),
    Generate(Site, Value, usize, Update),
    Cycle(Site),
    Ready(Result<Data, Error>),
}

pub(crate) struct Heap {
    pub statistics: Statistics,
    pub policy: CollectionPolicy,
    remaining: collect::Allowance,
    owner: Owner,
    cells: Table<Cell>,
    generators: Table<Generated>,
    scopes: Table<Scope>,
    roots: HashMap<UnitId, Value>,
    next_identity: u64,
    next_collection: u64,
}

impl Heap {
    pub fn new() -> Self {
        // A retained handle can outlive the evaluation and its allocations.
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let owner = NEXT
            .try_update(Ordering::Relaxed, Ordering::Relaxed, |id| id.checked_add(1))
            .expect("evaluation identifiers exhausted");
        Self {
            owner: Owner(owner),
            statistics: Statistics::default(),
            policy: CollectionPolicy::default(),
            remaining: collect::Allowance::new(0, 0),
            cells: Table::new(),
            generators: Table::new(),
            scopes: Table::new(),
            roots: HashMap::new(),
            next_identity: 0,
            next_collection: 0,
        }
    }

    pub fn owns(&self, value: Value) -> bool {
        value.owner == self.owner
    }

    pub fn arcanum(&mut self, payload: Value) -> Arcanum {
        let identity = Identity {
            owner: self.owner,
            serial: self.next_identity,
        };
        self.next_identity = self
            .next_identity
            .checked_add(1)
            .expect("Arcanum identities exhausted");
        Arcanum { identity, payload }
    }

    pub fn collection_id(&mut self) -> CollectionId {
        let id = CollectionId {
            owner: self.owner,
            serial: self.next_collection,
        };
        self.next_collection = self
            .next_collection
            .checked_add(1)
            .expect("collection identifiers exhausted");
        id
    }

    fn cell(&mut self, site: Site, state: State) -> usize {
        self.remaining.objects = self.remaining.objects.saturating_sub(1);
        self.statistics.cells_allocated += 1;
        self.cells.insert(Cell { site, state })
    }

    fn allocate(&mut self, site: Site, state: State) -> Value {
        Value {
            owner: self.owner,
            location: Location::Cell(self.cell(site, state)),
        }
    }

    fn suspend(&mut self, thunk: Thunk) -> Value {
        self.allocate(thunk.site, State::Suspended(Task::Expression(thunk.env)))
    }

    pub fn ready(&mut self, site: Site, value: Data) -> Value {
        self.allocate(site, State::Ready(Ok(value)))
    }

    pub fn generate(&mut self, site: Site, source: Generator) -> List {
        let len = match &source {
            Generator::Calls { len, .. } => *len,
            Generator::Entries(record) => record.len(),
            Generator::CodePoints(points) => {
                self.allocated_buffer(size_of_val(points.as_ref()));
                points.len()
            },
        };
        self.remaining.objects = self.remaining.objects.saturating_sub(1);
        self.statistics.generators_allocated += 1;
        let slot = self.generators.insert(Generated {
            site,
            source,
            elements: HashMap::new(),
        });
        let id = GeneratorId {
            owner: self.owner,
            slot: NonZeroUsize::new(slot + 1).unwrap(),
        };
        List::generated(self.collection_id(), id, len)
    }

    fn element(&mut self, slot: NonZeroUsize, index: usize) -> usize {
        let generator = &self.generators[slot.get() - 1];
        if let Some(&position) = generator.elements.get(&index) {
            return position;
        }
        let site = generator.site;
        let state = match &generator.source {
            Generator::Calls { function, .. } => State::Suspended(Task::Generate(*function, index)),
            Generator::CodePoints(points) => {
                State::Ready(Ok(Data::Number(Number::natural(points[index] as usize))))
            },
            Generator::Entries(record) => {
                let (key, value) = record.fields[index].clone();
                let name = self.ready(site, Data::String(key));
                State::Ready(Ok(Data::Record(Record::new(
                    self.collection_id(),
                    Arc::from([("name".into(), name), ("value".into(), value)]),
                ))))
            },
        };
        let position = self.cell(site, state);
        self.generators[slot.get() - 1]
            .elements
            .insert(index, position);
        position
    }

    pub fn site(&self, value: Value) -> Site {
        debug_assert!(self.owns(value));
        match value.location {
            Location::Cell(i) => self.cells[i].site,
            Location::Element(id, _) => self.generators[id.get() - 1].site,
        }
    }

    pub fn demand(&mut self, value: Value) -> Demand {
        debug_assert!(self.owns(value));
        // A generated handle reserves no cell until first demand. From
        // then on both kinds of computation share one update protocol.
        let position = match value.location {
            Location::Cell(i) => i,
            Location::Element(id, index) => self.element(id, index),
        };
        let cell = &mut self.cells[position];
        match &cell.state {
            State::Ready(result) => Demand::Ready(result.clone()),
            State::Evaluating(_) => Demand::Cycle(cell.site),
            State::Suspended(task) => {
                let task = *task;
                cell.state = State::Evaluating(task);
                let update = Update(position);
                match task {
                    Task::Expression(env) => Demand::Start(
                        Thunk {
                            site: cell.site,
                            env,
                        },
                        update,
                    ),
                    Task::Generate(function, index) => {
                        Demand::Generate(cell.site, function, index, update)
                    },
                }
            },
        }
    }

    // Generated elements share their generation site's location but do
    // not evaluate that source expression again.
    pub fn expression_site(&self, update: &Update) -> Option<Site> {
        let cell = &self.cells[update.0];
        matches!(cell.state, State::Evaluating(Task::Expression(_))).then_some(cell.site)
    }

    pub fn complete(&mut self, Update(position): Update, result: Result<Data, Error>) {
        let cell = &mut self.cells[position];
        debug_assert!(matches!(cell.state, State::Evaluating(_)));
        cell.state = State::Ready(result);
    }

    /// An interrupted observation establishes no result for this cell.
    pub fn cancel(&mut self, Update(position): Update) {
        let cell = &mut self.cells[position];
        let State::Evaluating(task) = cell.state else {
            unreachable!("each update corresponds to an active demand")
        };
        cell.state = State::Suspended(task);
    }

    /// Register a unit's root before its first demand. A back edge can
    /// reach the same computation while its first demand is in progress.
    pub fn root(&mut self, units: &Units, unit: UnitId) -> Value {
        if let Some(&root) = self.roots.get(&unit) {
            return root;
        }
        let root = self.suspend(Thunk {
            site: units.root(unit),
            env: Env(None),
        });
        self.roots.insert(unit, root);
        root
    }

    /// All lazy children of a call, collection or Arcanum use this rule.
    pub fn delay(&mut self, units: &Units, thunk: Thunk) -> Value {
        match units[thunk.site].kind {
            ExprKind::Reference(binding) => self.lookup(thunk.env, binding),
            _ => self.suspend(thunk),
        }
    }

    pub fn lookup(&self, env: Env, binding: BindingId) -> Value {
        let mut current = env;
        #[cfg(debug_assertions)]
        let mut remaining = self.scopes.occupied();
        while let Some(index) = current.0 {
            #[cfg(debug_assertions)]
            {
                remaining = remaining.checked_sub(1).expect("cyclic lexical parents");
            }
            let scope = &self.scopes[index];
            if let Some(value) = scope.bindings.get(&binding) {
                return *value;
            }
            current = scope.parent;
        }
        unreachable!("the IR guarantees lexical scope")
    }

    fn scope(&mut self, parent: Env, bindings: HashMap<BindingId, Value>) -> usize {
        self.remaining.objects = self.remaining.objects.saturating_sub(1);
        self.statistics.scopes_allocated += 1;
        self.scopes.insert(Scope { parent, bindings })
    }

    pub fn extend(&mut self, parent: Env, bindings: HashMap<BindingId, Value>) -> Env {
        if bindings.is_empty() {
            return parent;
        }
        Env(Some(self.scope(parent, bindings)))
    }

    pub fn recursive(&mut self, units: &Units, block: Thunk, definitions: &[BindingId]) -> Env {
        if definitions.is_empty() {
            return block.env;
        }
        // Install the scope first. Even a bare variable must stay suspended
        // until all its peers have locations in that same scope.
        let index = self.scope(block.env, HashMap::with_capacity(definitions.len()));
        let env = Env(Some(index));
        for &id in definitions {
            let BindingKind::Definition { value } = units[block.site.unit][id].kind else {
                unreachable!("where declares only definitions")
            };
            let thunk = Thunk {
                env,
                ..block.child(value)
            };
            let handle = self.suspend(thunk);
            self.scopes[index].bindings.insert(id, handle);
        }
        env
    }
}

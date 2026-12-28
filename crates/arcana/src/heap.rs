//! A non-moving, precisely traced heap of computations and environments.
//! All recursion goes through table indices, including during destruction.

mod bindings;
mod collect;
mod env;
mod table;

pub(crate) use bindings::Bindings;
pub use collect::CollectionPolicy;
pub(crate) use collect::{Marker, Trace};
pub(crate) use env::Env;
use env::Environments;
use table::Table;

use std::collections::HashMap;
use std::fmt;
use std::num::NonZeroUsize;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use arcana_computation::{CodeId, Template};

use crate::units::{Site, UnitId};
use crate::value::Data;
use crate::{Arcanum, Error, Identity, List, Number, Record, Statistics};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Owner(u64);

/// Lexical bindings always point to cells. A generator index can be
/// selected and demanded but cannot enter an environment directly.
#[derive(Clone, Copy, Hash, PartialEq, Eq)]
pub(crate) struct CellId(usize);

/// An opaque handle to a computation in one [`crate::Evaluation`].
/// Copying it preserves sharing. Handles have no language equality.
#[derive(Clone, Copy)]
pub struct Handle {
    owner: Owner,
    location: Location,
}

#[derive(Clone, Copy)]
enum Location {
    Cell(CellId),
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
    pub fn element(self, index: usize) -> Handle {
        Handle {
            owner: self.owner,
            location: Location::Element(self.slot, index),
        }
    }
}

impl fmt::Debug for Handle {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Handle").finish_non_exhaustive()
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

// Keep the origin even after memoization. A later cross-unit demand needs
// the same location information as the first one.
struct Cell {
    site: Site,
    state: State,
}

impl Cell {
    fn expression(unit: UnitId, template: Template, env: Env) -> Self {
        Self {
            site: Site {
                unit,
                id: template.origin,
            },
            state: State::Suspended(Task::Expression(template.code, env)),
        }
    }
}

/// Enough information to produce a list element at any index. Inspecting
/// a list shape alone never builds entry records or rational numbers.
pub(crate) enum Generator {
    Calls { len: usize, function: Handle },
    Entries(Record),
    CodePoints(Box<[char]>),
}

// An absent element is still suspended. Each requested index has its own
// cell, including when its computation fails or re-enters the generator.
struct Generated {
    site: Site,
    source: Generator,
    elements: HashMap<usize, CellId>,
}

#[derive(Clone, Copy)]
pub(crate) enum Task {
    Expression(CodeId, Env),
    Generate(Handle, usize),
}

enum State {
    Suspended(Task),
    Evaluating(Task),
    Ready(Result<Data, Error>),
}

/// Only starting a suspended computation can produce an update.
/// The machine must complete or cancel the update exactly once.
pub(crate) struct Update {
    target: Option<CellId>,
}

pub(crate) enum Demand {
    Start(Site, Task, Update),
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
    environments: Environments,
    roots: HashMap<UnitId, Handle>,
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
            environments: Environments::new(),
            roots: HashMap::new(),
            next_identity: 0,
            next_collection: 0,
        }
    }

    pub fn owns(&self, handle: Handle) -> bool {
        handle.owner == self.owner
    }

    pub fn arcanum(&mut self, payload: Handle) -> Arcanum {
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

    // Account for new backing stores where they enter the heap. Returning
    // a shared result or reading an IR string never pays for another copy.
    pub fn record(&mut self, fields: Arc<[(Arc<str>, Handle)]>) -> Record {
        self.remaining.buffer(size_of_val(fields.as_ref()));
        Record::new(self.collection_id(), fields)
    }

    pub fn list(&mut self, items: Arc<[Handle]>) -> List {
        self.remaining.buffer(size_of_val(items.as_ref()));
        List::stored(self.collection_id(), items)
    }

    pub fn text(&mut self, text: String) -> Arc<str> {
        self.remaining.buffer(text.len());
        text.into()
    }

    // Literal and arithmetic results can grow arbitrarily large. Native
    // indices, lengths and scalar values always fit in a machine word.
    pub fn computed_number(&mut self, number: Number) -> Data {
        self.remaining.buffer(number.storage_bytes());
        Data::Number(number)
    }

    fn charge_cell(&mut self) {
        self.remaining.object();
        self.statistics.cells_allocated += 1;
    }

    fn insert_cell(&mut self, cell: Cell) -> CellId {
        self.charge_cell();
        CellId(self.cells.insert(cell))
    }

    #[must_use = "initialize the reserved cell during this transition"]
    fn reserve_cell(&mut self) -> CellId {
        self.charge_cell();
        CellId(self.cells.reserve())
    }

    fn initialize_cell(&mut self, id: CellId, cell: Cell) {
        self.cells.initialize(id.0, cell);
    }

    pub fn handle(&self, cell: CellId) -> Handle {
        Handle {
            owner: self.owner,
            location: Location::Cell(cell),
        }
    }

    pub fn ready(&mut self, site: Site, value: Data) -> CellId {
        self.insert_cell(Cell {
            site,
            state: State::Ready(Ok(value)),
        })
    }

    pub fn generate(&mut self, site: Site, source: Generator) -> List {
        let len = match &source {
            Generator::Calls { len, .. } => *len,
            Generator::Entries(record) => record.len(),
            Generator::CodePoints(points) => {
                self.remaining.buffer(size_of_val(points.as_ref()));
                points.len()
            },
        };
        self.remaining.object();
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

    fn element(&mut self, slot: NonZeroUsize, index: usize) -> CellId {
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
                let cell = self.ready(site, Data::String(key));
                let name = self.handle(cell);
                let fields = Arc::from([("name".into(), name), ("value".into(), value)]);
                State::Ready(Ok(Data::Record(self.record(fields))))
            },
        };
        let position = self.insert_cell(Cell { site, state });
        self.generators[slot.get() - 1]
            .elements
            .insert(index, position);
        position
    }

    pub fn site(&self, handle: Handle) -> Site {
        debug_assert!(self.owns(handle));
        match handle.location {
            Location::Cell(id) => self.cells[id.0].site,
            Location::Element(id, _) => self.generators[id.get() - 1].site,
        }
    }

    pub fn demand(&mut self, handle: Handle) -> Demand {
        debug_assert!(self.owns(handle));
        // A generated handle reserves no cell until first demand. From
        // then on both kinds of computation share one update protocol.
        let position = match handle.location {
            Location::Cell(i) => i,
            Location::Element(id, index) => self.element(id, index),
        };
        let cell = &mut self.cells[position.0];
        match &cell.state {
            State::Ready(result) => Demand::Ready(result.clone()),
            State::Evaluating(_) => Demand::Cycle(cell.site),
            State::Suspended(task) => {
                let task = *task;
                cell.state = State::Evaluating(task);
                Demand::Start(
                    cell.site,
                    task,
                    Update {
                        target: Some(position),
                    },
                )
            },
        }
    }

    pub fn complete(&mut self, update: Update, result: Result<Data, Error>) {
        let Some(position) = update.target else {
            return;
        };
        let cell = &mut self.cells[position.0];
        debug_assert!(matches!(cell.state, State::Evaluating(_)));
        cell.state = State::Ready(result);
    }

    /// An interrupted observation establishes no result for this cell.
    pub fn cancel(&mut self, update: Update) {
        let Some(position) = update.target else {
            return;
        };
        let cell = &mut self.cells[position.0];
        let State::Evaluating(task) = cell.state else {
            unreachable!("each update corresponds to an active demand")
        };
        cell.state = State::Suspended(task);
    }

    /// Register a unit's root before its first demand. A back edge can
    /// reach the same computation while its first demand is in progress.
    pub fn root(&mut self, unit: UnitId, template: Template) -> Handle {
        if let Some(&root) = self.roots.get(&unit) {
            return root;
        }
        debug_assert!(template.captures.is_empty());
        let cell = self.insert_cell(Cell::expression(unit, template, Env::default()));
        let root = self.handle(cell);
        self.roots.insert(unit, root);
        root
    }
}

//! Computations and lexical environments live as long as the evaluation.
//! All recursion goes through table indices, including during destruction.

use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicU64, Ordering};

use arcana_ir::{BindingId, BindingKind, ExprId, ExprKind};

use crate::units::{Site, UnitId, Units};
use crate::value::Data;
use crate::{Arcanum, Error, Identity};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Owner(u64);

/// An opaque handle to a computation in one [`crate::Evaluation`].
/// Copying it preserves sharing. Handles have no language equality.
#[derive(Clone, Copy)]
pub struct Value {
    owner: Owner,
    location: usize,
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

enum State {
    Suspended(Env),
    Evaluating(Env),
    Ready(Result<Data, Error>),
}

/// Only starting a suspended computation can produce an update.
/// The machine must complete or cancel the update exactly once.
pub(crate) struct Update(Value);

pub(crate) enum Demand {
    Start(Thunk, Update),
    Cycle(Site),
    Ready(Result<Data, Error>),
}

pub(crate) struct Heap {
    owner: Owner,
    cells: Vec<Cell>,
    scopes: Vec<Scope>,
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
            cells: Vec::new(),
            scopes: Vec::new(),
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

    fn suspend(&mut self, thunk: Thunk) -> Value {
        let location = self.cells.len();
        self.cells.push(Cell {
            site: thunk.site,
            state: State::Suspended(thunk.env),
        });
        Value {
            owner: self.owner,
            location,
        }
    }

    pub fn site(&self, value: Value) -> Site {
        debug_assert!(self.owns(value));
        self.cells[value.location].site
    }

    pub fn demand(&mut self, value: Value) -> Demand {
        debug_assert!(self.owns(value));
        let cell = &mut self.cells[value.location];
        match &cell.state {
            State::Ready(result) => Demand::Ready(result.clone()),
            State::Evaluating(_) => Demand::Cycle(cell.site),
            State::Suspended(env) => {
                let thunk = Thunk {
                    site: cell.site,
                    env: *env,
                };
                cell.state = State::Evaluating(*env);
                Demand::Start(thunk, Update(value))
            },
        }
    }

    pub fn complete(&mut self, Update(value): Update, result: Result<Data, Error>) {
        debug_assert!(self.owns(value));
        let cell = &mut self.cells[value.location];
        debug_assert!(matches!(cell.state, State::Evaluating(_)));
        cell.state = State::Ready(result);
    }

    /// An interrupted observation establishes no result for this cell.
    pub fn cancel(&mut self, Update(value): Update) {
        let cell = &mut self.cells[value.location];
        let State::Evaluating(env) = cell.state else {
            unreachable!("each update corresponds to an active demand")
        };
        cell.state = State::Suspended(env);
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
        while let Some(index) = current.0 {
            let scope = &self.scopes[index];
            if let Some(value) = scope.bindings.get(&binding) {
                return *value;
            }
            current = scope.parent;
        }
        unreachable!("the IR guarantees lexical scope")
    }

    fn scope(&mut self, parent: Env, bindings: HashMap<BindingId, Value>) -> usize {
        let index = self.scopes.len();
        self.scopes.push(Scope { parent, bindings });
        index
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

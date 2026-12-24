//! Computations and lexical environments live as long as the evaluation.
//! All recursion goes through table indices, including during destruction.

use std::collections::HashMap;
use std::ops::{Index, IndexMut};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use arcana_ir::{BindingId, BindingKind, ExprId, ExprKind};

use crate::units::{Site, UnitId, Units};
use crate::{Arcanum, Error, Identity, List, Number, Record, Value, View};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Owner(u64);

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Location(usize);

/// Tracks a constructed collection through aliases during structural equality.
/// This is private to the evaluator and never appears in a consumer view.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct CollectionId(u64);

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

pub(crate) enum Cell {
    Suspended(Thunk),
    Evaluating(Site),
    Ready(Result<Data, Error>),
}

/// The internal result retains a closure for calls made by Arcana code.
#[derive(Clone)]
pub(crate) enum Data {
    Null,
    Boolean(bool),
    Number(Number),
    String(Arc<str>),
    Record(CollectionId, Record),
    List(CollectionId, List),
    Function(Thunk),
    Arcanum(Arcanum),
}

impl Data {
    pub fn view(self) -> View {
        match self {
            Self::Null => View::Null,
            Self::Boolean(value) => View::Boolean(value),
            Self::Number(value) => View::Number(value),
            Self::String(value) => View::String(value),
            Self::Record(_, value) => View::Record(value),
            Self::List(_, value) => View::List(value),
            Self::Function(_) => View::Function,
            Self::Arcanum(value) => View::Arcanum(value),
        }
    }

    pub fn kind(&self) -> &'static str {
        match self {
            Self::Null => "null",
            Self::Boolean(_) => "Boolean",
            Self::Number(_) => "number",
            Self::String(_) => "string",
            Self::Record(..) => "record",
            Self::List(..) => "list",
            Self::Function(_) => "function",
            Self::Arcanum(_) => "Arcanum",
        }
    }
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
        let id = CollectionId(self.next_collection);
        self.next_collection = self
            .next_collection
            .checked_add(1)
            .expect("collection identifiers exhausted");
        id
    }

    fn suspend(&mut self, thunk: Thunk) -> Value {
        let location = Location(self.cells.len());
        self.cells.push(Cell::Suspended(thunk));
        Value {
            owner: self.owner,
            location,
        }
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

    pub fn extend(&mut self, parent: Env, bindings: HashMap<BindingId, Value>) -> Env {
        if bindings.is_empty() {
            return parent;
        }
        let env = Env(Some(self.scopes.len()));
        self.scopes.push(Scope { parent, bindings });
        env
    }

    pub fn recursive(&mut self, units: &Units, block: Thunk, definitions: &[BindingId]) -> Env {
        // Every right-hand side captures the scope we are about to install.
        // Even a bare variable must wait until all its peers have locations.
        let env = Env(Some(self.scopes.len()));
        let bindings = definitions
            .iter()
            .map(|&id| {
                let BindingKind::Definition { value } = units[block.site.unit][id].kind else {
                    unreachable!("where declares only definitions")
                };
                let thunk = Thunk {
                    env,
                    ..block.child(value)
                };
                (id, self.suspend(thunk))
            })
            .collect();
        self.extend(block.env, bindings)
    }
}

impl Index<Value> for Heap {
    type Output = Cell;

    fn index(&self, value: Value) -> &Cell {
        debug_assert!(self.owns(value));
        &self.cells[value.location.0]
    }
}

impl IndexMut<Value> for Heap {
    fn index_mut(&mut self, value: Value) -> &mut Cell {
        debug_assert!(self.owns(value));
        &mut self.cells[value.location.0]
    }
}

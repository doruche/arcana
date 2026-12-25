//! Lexical environments store values in the declaration order checked by
//! the IR. Only handles in those slots can cross source unit boundaries.

use std::num::NonZeroUsize;

use arcana_ir::{BindingId, BindingKind, BindingPosition, ExprId, ExprKind};

use super::{Heap, Marker, Trace, Value};
use crate::units::{Site, Units};

#[derive(Clone, Copy, Default)]
pub(crate) struct Env(pub(super) Option<NonZeroUsize>);

pub(super) struct Scope {
    parent: Env,
    owner: ExprId,
    bindings: Bindings,
}

// A unary call needs no separate allocation for its argument.
pub(crate) enum Bindings {
    One(Value),
    Many(Box<[Value]>),
}

impl Bindings {
    pub fn new(mut values: impl ExactSizeIterator<Item = Value>) -> Self {
        if values.len() == 1 {
            Self::One(values.next().unwrap())
        } else {
            Self::Many(values.collect())
        }
    }

    fn buffer_bytes(&self) -> usize {
        match self {
            Self::One(_) => 0,
            Self::Many(values) => size_of_val(values.as_ref()),
        }
    }

    fn values(&self) -> &[Value] {
        match self {
            Self::One(value) => std::slice::from_ref(value),
            Self::Many(values) => values,
        }
    }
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

    pub fn capture(mut self, units: &Units) -> Self {
        if units[self.site.unit].is_closed(self.site.expr) {
            self.env = Env::default();
        }
        self
    }
}

impl Heap {
    /// All lazy children of a call, collection or Arcanum use this rule.
    pub fn delay(&mut self, units: &Units, thunk: Thunk) -> Value {
        let unit = &units[thunk.site.unit];
        match unit[thunk.site.expr].kind {
            ExprKind::Reference(id) => self.lookup(thunk.env, unit.binding_position(id)),
            _ => self.suspend(thunk.capture(units)),
        }
    }

    pub fn lookup(&self, env: Env, binding: BindingPosition) -> Value {
        let mut current = env;
        #[cfg(debug_assertions)]
        let mut remaining = self.scopes.occupied();
        while let Some(index) = current.0 {
            #[cfg(debug_assertions)]
            {
                remaining = remaining.checked_sub(1).expect("cyclic lexical parents");
            }
            let scope = &self.scopes[index.get() - 1];
            if scope.owner == binding.owner {
                return scope.bindings.values()[binding.index];
            }
            current = scope.parent;
        }
        unreachable!("the IR guarantees lexical scope")
    }

    fn scope(&mut self, owner: Thunk, bindings: Bindings) -> NonZeroUsize {
        self.remaining.objects = self.remaining.objects.saturating_sub(1);
        self.statistics.scopes_allocated += 1;
        self.allocated_buffer(bindings.buffer_bytes());
        let index = self.scopes.insert(Scope {
            parent: owner.env,
            owner: owner.site.expr,
            bindings,
        });
        NonZeroUsize::new(index + 1).unwrap()
    }

    pub fn extend(&mut self, closure: Thunk, bindings: Bindings) -> Env {
        if bindings.values().is_empty() {
            return closure.env;
        }
        Env(Some(self.scope(closure, bindings)))
    }

    pub fn recursive(&mut self, units: &Units, block: Thunk, definitions: &[BindingId]) -> Env {
        if definitions.is_empty() {
            return block.env;
        }
        // Reserve the scope before building its cells. No collection or
        // lookup can run until every peer, even an alias, has a location.
        let index = self.scope(block.capture(units), Bindings::Many(Box::default()));
        let env = Env(Some(index));
        let bindings = Bindings::new(definitions.iter().map(|&id| {
            let BindingKind::Definition { value } = units[block.site.unit][id].kind else {
                unreachable!("where declares only definitions")
            };
            let thunk = Thunk {
                env,
                ..block.child(value)
            };
            self.suspend(thunk.capture(units))
        }));
        self.allocated_buffer(bindings.buffer_bytes());
        self.scopes[index.get() - 1].bindings = bindings;
        env
    }
}

impl Trace for Scope {
    fn trace(&self, marker: &mut Marker) {
        let Self {
            parent,
            owner: _,
            bindings,
        } = self;
        parent.trace(marker);
        marker.buffer(bindings.buffer_bytes());
        for value in bindings.values() {
            value.trace(marker);
        }
    }
}

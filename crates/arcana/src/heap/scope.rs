//! Lexical scopes store cell IDs in declaration order. Captured cells and
//! argument cells can refer to computations in other source units.

use arcana_ir::{BindingId, BindingKind, BindingPosition, Captures, ExprId, ExprKind};

use super::{CellId, Heap, Marker, State, Task, Trace, Value};
use crate::units::{Site, Units};

#[derive(Clone, Copy, Default)]
pub(crate) enum Env {
    #[default]
    Empty,
    // All free references in the captured expression denote this cell.
    // Any declarations introduced later are resolved before reaching it.
    One(CellId),
    Scope(usize),
}

pub(super) struct Scope {
    parent: Env,
    owner: ExprId,
    bindings: Bindings,
}

// A unary call needs no separate allocation for its argument.
pub(crate) enum Bindings {
    One(CellId),
    Many(Box<[CellId]>),
}

impl Bindings {
    pub fn new(mut values: impl ExactSizeIterator<Item = CellId>) -> Self {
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

    fn values(&self) -> &[CellId] {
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

    // Looking up a lexical cell never demands it. A suspended application,
    // a closure and an operand waiting on another result use this same rule.
    pub fn capture(mut self, units: &Units, heap: &Heap) -> Self {
        let unit = &units[self.site.unit];
        self.env = match unit.captures(self.site.expr) {
            Captures::None => Env::Empty,
            Captures::One(id) => Env::One(heap.binding(self.env, unit.binding_position(id))),
            Captures::Multiple => self.env,
        };
        self
    }
}

impl Heap {
    /// All lazy children of a call, collection or Arcanum use this rule.
    pub fn delay(&mut self, units: &Units, thunk: Thunk) -> Value {
        let cell = self.delay_cell(units, thunk);
        self.value(cell)
    }

    pub fn delay_cell(&mut self, units: &Units, thunk: Thunk) -> CellId {
        let unit = &units[thunk.site.unit];
        match unit[thunk.site.expr].kind {
            ExprKind::Reference(id) => self.binding(thunk.env, unit.binding_position(id)),
            _ => self.suspend(thunk.capture(units, self)),
        }
    }

    pub fn lookup(&self, env: Env, binding: BindingPosition) -> Value {
        self.value(self.binding(env, binding))
    }

    fn binding(&self, env: Env, binding: BindingPosition) -> CellId {
        let mut current = env;
        #[cfg(debug_assertions)]
        let mut remaining = self.scopes.occupied();
        while let Env::Scope(index) = current {
            #[cfg(debug_assertions)]
            {
                remaining = remaining.checked_sub(1).expect("cyclic lexical parents");
            }
            let scope = &self.scopes[index];
            if scope.owner == binding.owner {
                return scope.bindings.values()[binding.index];
            }
            current = scope.parent;
        }
        let Env::One(value) = current else {
            unreachable!("the IR guarantees lexical scope")
        };
        value
    }

    fn scope(&mut self, owner: Thunk, bindings: Bindings) -> usize {
        self.remaining.objects = self.remaining.objects.saturating_sub(1);
        self.statistics.scopes_allocated += 1;
        self.allocated_buffer(bindings.buffer_bytes());
        self.scopes.insert(Scope {
            parent: owner.env,
            owner: owner.site.expr,
            bindings,
        })
    }

    pub fn extend(&mut self, closure: Thunk, bindings: Bindings) -> Env {
        if bindings.values().is_empty() {
            return closure.env;
        }
        Env::Scope(self.scope(closure, bindings))
    }

    pub fn recursive(&mut self, units: &Units, block: Thunk, definitions: &[BindingId]) -> Env {
        if definitions.is_empty() {
            return block.env;
        }
        // Reserve all cells before resolving a single capture. This
        // permits forward references, aliases and recursive definitions.
        // No demand or collection can occur between these two passes.
        let bindings = Bindings::new(definitions.iter().map(|&id| {
            let BindingKind::Definition { value } = units[block.site.unit][id].kind else {
                unreachable!("where declares only definitions")
            };
            self.suspend(block.child(value))
        }));
        let index = self.scope(block.capture(units, self), bindings);
        let env = Env::Scope(index);
        for &CellId(slot) in self.scopes[index].bindings.values() {
            let site = self.cells[slot].site;
            let captured = Thunk { site, env }.capture(units, self);
            self.cells[slot].state = State::Suspended(Task::Expression(captured.env));
        }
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

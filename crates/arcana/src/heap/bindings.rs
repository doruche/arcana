//! Interpret capture plans at dynamic sharing boundaries. The unit of
//! the code gives each local its meaning. Argument cells can originate
//! in another unit, and equal maps can share storage across units.

use arcana_computation::{CapturePlan, Local, Operand, Template, Unit};

use super::{CellId, Env, Handle, Heap};
use crate::units::{UnitId, Units};

/// A lexical environment interpreted in the unit that owns the code.
pub(crate) struct Bindings<'a> {
    unit: UnitId,
    code: &'a Unit,
    env: Env,
}

impl<'a> Bindings<'a> {
    pub fn new(units: &'a Units, unit: UnitId, env: Env) -> Self {
        Self {
            unit,
            code: &units[unit],
            env,
        }
    }

    pub fn lookup(&self, heap: &Heap, local: Local) -> CellId {
        heap.binding(self.env, local)
    }

    /// Project a plan from this unit at the current lexical scope.
    pub fn capture(&self, heap: &mut Heap, plan: CapturePlan) -> Env {
        heap.project(self.env, self.code.captures(plan))
    }

    pub fn cell(&self, heap: &mut Heap, operand: Operand) -> CellId {
        match operand {
            Operand::Reuse(local) => self.lookup(heap, local),
            Operand::Delay(template) => {
                let env = self.capture(heap, template.captures);
                heap.suspend(self.unit, template, env)
            },
        }
    }

    pub fn handle(&self, heap: &mut Heap, operand: Operand) -> Handle {
        let cell = self.cell(heap, operand);
        heap.handle(cell)
    }

    pub fn recursive(
        &self,
        heap: &mut Heap,
        definitions: &[(Local, Template)],
        body: CapturePlan,
    ) -> Env {
        // Every definition, even a bare alias, gets its own suspension.
        // No demand or collection can occur between the two passes.
        let bindings: Vec<_> = definitions
            .iter()
            .map(|&(local, rhs)| {
                let cell = heap.suspend(self.unit, rhs, Env::default());
                (local, cell)
            })
            .collect();
        let group = Self {
            env: heap.extend(self.env, &bindings),
            ..*self
        };
        for (&(_, rhs), (_, cell)) in definitions.iter().zip(bindings) {
            let captured = group.capture(heap, rhs.captures);
            heap.set_environment(cell, captured);
        }
        group.capture(heap, body)
    }
}

//! Interpret capture plans at dynamic sharing boundaries. The unit of
//! the code gives each local its meaning. Argument cells can originate
//! in another unit, and equal maps can share storage across units.

use arcana_computation::{CapturePlan, Local, Operand, Template, Unit};

use super::{Heap, Units, Value};
use crate::heap::{CellId, Env};
use crate::units::UnitId;

pub(super) struct Bindings<'a> {
    unit: UnitId,
    code: &'a Unit,
    env: Env,
}

impl<'a> Bindings<'a> {
    pub(super) fn new(units: &'a Units, unit: UnitId, env: Env) -> Self {
        Self {
            unit,
            code: &units[unit],
            env,
        }
    }

    pub(super) fn capture(&self, heap: &mut Heap, plan: CapturePlan) -> Env {
        heap.project(self.env, self.code.captures(plan))
    }

    pub(super) fn operand(&self, heap: &mut Heap, operand: Operand) -> CellId {
        match operand {
            Operand::Reuse(local) => heap.binding(self.env, local),
            Operand::Delay(template) => {
                let env = self.capture(heap, template.captures);
                heap.suspend(self.unit, template, env)
            },
        }
    }

    pub(super) fn delay(&self, heap: &mut Heap, operand: Operand) -> Value {
        let cell = self.operand(heap, operand);
        heap.value(cell)
    }

    pub(super) fn recursive(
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
                let cell = heap.suspend(self.unit, rhs, Env::Empty);
                (local, cell)
            })
            .collect();
        let env = heap.extend(self.env, &bindings);
        for (&(_, rhs), (_, cell)) in definitions.iter().zip(bindings) {
            let captured = heap.project(env, self.code.captures(rhs.captures));
            heap.set_environment(cell, captured);
        }
        heap.project(env, self.code.captures(body))
    }
}

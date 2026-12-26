//! Interpret capture plans at dynamic sharing boundaries. A scope always
//! belongs to the unit whose code names its locals, even when an argument
//! cell belongs to another unit.

use arcana_computation::{Capture, CodeId, Local, Operand, Template, Unit};

use super::{Heap, Site, Thunk, Units, Value};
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

    pub(super) fn site(&self, code: CodeId) -> Site {
        Site {
            unit: self.unit,
            code,
        }
    }

    pub(super) fn capture(&self, heap: &mut Heap, plan: Capture) -> Env {
        heap.project(self.env, self.code.captures(plan))
    }

    pub(super) fn operand(&self, heap: &mut Heap, operand: Operand) -> CellId {
        match operand {
            Operand::Reuse(local) => heap.binding(self.env, local),
            Operand::Delay(template) => {
                let env = self.capture(heap, template.captures);
                heap.suspend(Thunk {
                    site: self.site(template.code),
                    env,
                })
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
        body: Capture,
    ) -> Env {
        // Every definition, even a bare alias, gets its own suspension.
        // No demand or collection can occur between the two passes.
        let bindings = definitions
            .iter()
            .map(|&(local, rhs)| {
                let cell = heap.suspend(Thunk {
                    site: self.site(rhs.code),
                    env: Env::Empty,
                });
                (local, cell)
            })
            .collect();
        let env = heap.extend(self.env, bindings);
        for &(local, rhs) in definitions {
            let cell = heap.binding(env, local);
            let captured = heap.project(env, self.code.captures(rhs.captures));
            heap.set_environment(cell, captured);
        }
        heap.project(env, self.code.captures(body))
    }
}

//! Both source calls and generated elements check arity before preparing
//! any arguments. The callee chooses which of the handles to demand.

use std::sync::Arc;

use arcana_computation::Arguments;

use super::{
    Bindings, Control, Data, Env, Error, ErrorKind, Eval, Frame, Function, Heap, Machine, Number,
    Site, Thunk, Units, Value,
};
use crate::heap::CellId;

pub(super) enum Call {
    Source(Site, Env, Arc<Arguments>),
    Generated(Site, usize),
}

impl Call {
    pub(super) fn site(&self) -> Site {
        match self {
            Self::Source(site, ..) | Self::Generated(site, _) => *site,
        }
    }

    // Use the same argument producer for fixed-size native signatures and
    // variable-length parameter lists. Each position is prepared once.
    fn arguments<'a>(
        self,
        units: &'a Units,
        heap: &'a mut Heap,
        expected: usize,
    ) -> Result<impl FnMut(usize) -> CellId + 'a, Error> {
        let count = match &self {
            Self::Source(_, _, arguments) => arguments.operands().len(),
            Self::Generated(..) => 1,
        };
        if count != expected {
            return Err(units.error(
                self.site(),
                ErrorKind::ArityMismatch,
                format!("argument count mismatch (expected {expected}, got {count})"),
            ));
        }
        Ok(move |i| match &self {
            Self::Source(site, env, arguments) => {
                Bindings::new(units, site.unit, *env).operand(heap, arguments.operands()[i])
            },
            Self::Generated(site, index) => {
                heap.ready(*site, Data::Number(Number::natural(*index)))
            },
        })
    }
}

impl Machine<'_> {
    pub(super) fn call(&mut self, call: Call, callee: Data) -> Result<Control, Error> {
        let site = call.site();
        match callee {
            Data::Function(Function::Native(id)) => self.start_native(call, id),
            Data::Function(Function::Closure { unit, lambda, env }) => {
                let parameters = &lambda.parameters;
                let arguments = call.arguments(self.units, self.heap, parameters.len())?;
                let cells = (0..parameters.len()).map(arguments);
                let bindings = parameters.iter().copied().zip(cells).collect();
                let env = self.heap.extend(env, bindings);
                if site.unit != unit {
                    self.stack
                        .push(Frame::Context(site, "function called here"));
                }
                Ok(Eval(Thunk {
                    site: Site {
                        unit,
                        code: lambda.body,
                    },
                    env,
                }))
            },
            _ => Err(self.mismatch(site, "function", &callee)),
        }
    }

    pub(super) fn native_arguments<const N: usize>(
        &mut self,
        call: Call,
    ) -> Result<[Value; N], Error> {
        let arguments = call.arguments(self.units, self.heap, N)?;
        let cells = std::array::from_fn(arguments);
        Ok(cells.map(|cell| self.heap.value(cell)))
    }
}

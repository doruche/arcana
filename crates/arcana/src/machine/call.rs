//! Both source calls and generated elements check arity before preparing
//! any arguments. The callee chooses which of the handles to demand.

use arcana_ir::{ExprId, ExprKind};

use super::{
    Control, Data, Error, ErrorKind, Eval, Frame, Function, Heap, Machine, Marker, Number, Site,
    Thunk, Trace, Units, Value,
};
use crate::heap::{Bindings, CellId};

pub(super) enum Call {
    Source(Thunk),
    Generated(Site, usize),
}

impl Call {
    pub(super) fn site(&self) -> Site {
        match self {
            Self::Source(thunk) => thunk.site,
            Self::Generated(site, _) => *site,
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
        enum Arguments<'a> {
            Source(Thunk, &'a [ExprId]),
            Index(usize),
        }
        let site = self.site();
        let (count, arguments) = match self {
            Self::Source(caller) => {
                let ExprKind::Call { arguments, .. } = &units[site].kind else {
                    unreachable!("call frame points to a call")
                };
                (arguments.len(), Arguments::Source(caller, arguments))
            },
            Self::Generated(_, index) => (1, Arguments::Index(index)),
        };
        if count != expected {
            return Err(units.error(
                site,
                ErrorKind::ArityMismatch,
                format!("argument count mismatch (expected {expected}, got {count})"),
            ));
        }
        Ok(move |i| match arguments {
            Arguments::Source(caller, exprs) => heap.delay_cell(units, caller.child(exprs[i])),
            Arguments::Index(index) => heap.ready(site, Data::Number(Number::natural(index))),
        })
    }
}

impl Machine<'_> {
    pub(super) fn call(&mut self, call: Call, callee: Data) -> Result<Control, Error> {
        let site = call.site();
        match callee {
            Data::Function(Function::Native(id)) => self.start_native(call, id),
            Data::Function(Function::Closure(closure)) => {
                let ExprKind::Lambda { parameters, body } = &self.units[closure.site].kind else {
                    unreachable!("closure points to a lambda")
                };
                let n = parameters.len();
                let arguments = call.arguments(self.units, self.heap, n)?;
                let bindings = Bindings::new((0..n).map(arguments));
                let env = self.heap.extend(closure, bindings);
                if site.unit != closure.site.unit {
                    self.stack
                        .push(Frame::Context(site, "function called here"));
                }
                Ok(Eval(Thunk {
                    env,
                    ..closure.child(*body)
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

impl Trace for Call {
    fn trace(&self, marker: &mut Marker) {
        match self {
            Self::Source(caller) => caller.trace(marker),
            Self::Generated(_, _) => {},
        }
    }
}

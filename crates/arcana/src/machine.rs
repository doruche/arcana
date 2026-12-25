//! One observation runs an explicit stack of demands and continuations.
//! The stack is local to this request. The heap survives success and failure.

mod equality;
mod native;

use std::sync::Arc;

use arcana_ir::{BinaryOp, ExprId, ExprKind, UnaryOp};
use arcana_resolver::Target;

use crate::heap::{self, Heap, Marker, Thunk, Trace, Update};
use crate::number::Arithmetic;
use crate::units::{Site, Units};
use crate::value::{Data, Function};
use crate::{Error, ErrorKind, List, Number, Record, Value};
use equality::Comparison;

enum Control {
    Eval(Thunk),
    Demand(Value),
    Return(Data),
}

use Control::{Demand, Eval, Return};

// Both syntactic calls and generated elements apply a function through
// the same arity check, binding rules and continuation stack.
enum Call {
    Source(Thunk),
    Generated(Site, usize),
}

enum Frame {
    Update(Update),
    Context(Site, &'static str),
    Branch(Site, Thunk, Thunk),
    Call(Call),
    Native(Site, native::Step),
    Select(Site, Arc<str>),
    Collection(Site, Thunk),
    Index(Site, List),
    Negate(Site),
    Not(Site),
    Decipher(Site),
    Binary(Site, BinaryOp, Thunk),
    Boolean(Site),
    Arithmetic(Site, Arithmetic, Number),
    Order(Site, fn(&Number, &Number) -> bool, Number),
    CompareLeft(Box<Comparison>, Value),
    CompareRight(Box<Comparison>, Data),
}

struct Machine<'a> {
    units: &'a mut Units,
    heap: &'a mut Heap,
    stack: Vec<Frame>,
}

pub(crate) fn observe(
    units: &mut Units,
    heap: &mut Heap,
    value: Value,
    budget: Option<&mut usize>,
) -> Result<Option<Data>, Error> {
    let mut machine = Machine {
        units,
        heap,
        stack: Vec::new(),
    };
    machine
        .run(value, budget)
        .map_err(|error| machine.unwind(error))
}

impl Machine<'_> {
    fn unwind(&mut self, mut error: Error) -> Error {
        // A shared computation caches the path starting at that computation.
        // Only after its update do we attach the requesting unit's context.
        while let Some(frame) = self.stack.pop() {
            match frame {
                Frame::Update(update) => {
                    // Recover the delayed call at this sharing boundary
                    // without retaining a frame per local tail call.
                    if let Some(site) = update.expression
                        && matches!(self.units[site].kind, ExprKind::Call { .. })
                    {
                        error = self.units.delayed_call(error, site);
                    }
                    self.heap.complete(update, Err(error.clone()));
                },
                Frame::Context(site, message) => error = self.units.context(error, site, message),
                Frame::CompareLeft(comparison, _) | Frame::CompareRight(comparison, _) => {
                    error = comparison.context(self.units, error);
                },
                _ => {},
            }
        }
        error
    }

    // An outer value can already be ready when accessing a field, element,
    // argument or payload starts a new demand in a different unit.
    fn demand_from(&mut self, site: Site, value: Value, message: &'static str) -> Control {
        if site.unit != self.heap.site(value).unit {
            self.stack.push(Frame::Context(site, message));
        }
        Demand(value)
    }

    fn run(&mut self, root: Value, mut budget: Option<&mut usize>) -> Result<Option<Data>, Error> {
        let mut next = Demand(root);
        loop {
            let stats = &mut self.heap.statistics;
            stats.peak_stack_depth = stats.peak_stack_depth.max(self.stack.len());
            if let Some(steps) = budget.as_deref_mut() {
                if *steps == 0 {
                    // Exhaustion is a consumer decision. Never cache it as a failure.
                    while let Some(frame) = self.stack.pop() {
                        if let Frame::Update(update) = frame {
                            self.heap.cancel(update);
                        }
                    }
                    return Ok(None);
                }
                *steps -= 1;
            }
            // No Rust local holds an unregistered temporary across this
            // boundary. Never collect in the middle of a transition.
            if self.heap.due() {
                self.heap.collect(|marker| {
                    next.trace(marker);
                    marker.stack(&self.stack);
                    self.stack.iter_mut().filter_map(|frame| match frame {
                        Frame::Update(update) => Some(update),
                        _ => None,
                    })
                });
            }
            let stats = &mut self.heap.statistics;
            stats.steps = stats.steps.saturating_add(1);
            next = match next {
                Demand(value) => self.demand(value)?,
                Eval(thunk) => self.eval(thunk)?,
                Return(data) => match self.stack.pop() {
                    None => return Ok(Some(data)),
                    Some(frame) => self.resume(frame, data)?,
                },
            };
        }
    }

    fn demand(&mut self, value: Value) -> Result<Control, Error> {
        match self.heap.demand(value) {
            heap::Demand::Ready(result) => result.map(Return),
            heap::Demand::Cycle(site) => Err(self.units.error(
                site,
                ErrorKind::CyclicDemand,
                "cyclic demand for an unfinished computation",
            )),
            heap::Demand::Generate(site, generator, index, update) => {
                self.stack.push(Frame::Update(update));
                self.stack.push(Frame::Call(Call::Generated(site, index)));
                Ok(self.demand_from(site, generator, "generator demanded here"))
            },
            heap::Demand::Start(thunk, update) => {
                self.stack.push(Frame::Update(update));
                Ok(Eval(thunk))
            },
        }
    }

    fn eval(&mut self, thunk: Thunk) -> Result<Control, Error> {
        let Thunk { site, env } = thunk;
        let unit = &self.units[site.unit];
        let expr = &unit[site.expr];
        let child = |id| thunk.child(id);
        Ok(match &expr.kind {
            ExprKind::Null => Return(Data::Null),
            ExprKind::Boolean(value) => Return(Data::Boolean(*value)),
            ExprKind::Integer => {
                let n = Number::literal(unit.text(&expr.range));
                self.heap.allocated_buffer(n.storage_bytes());
                Return(Data::Number(n))
            },
            ExprKind::String(value) => Return(Data::String(value.clone())),
            ExprKind::Reference(id) => {
                let value = self.heap.lookup(env, unit.binding_position(*id));
                self.demand_from(site, value, "binding demanded here")
            },
            ExprKind::SourceRef { content_range } => {
                match self.units.resolve(site, content_range.clone())? {
                    Target::Native(id) => Return(Data::Function(Function::Native(id))),
                    Target::File(path) => {
                        self.stack.push(Frame::Context(site, "referenced here"));
                        let target = self.units.file(path)?;
                        Demand(self.heap.root(self.units, target))
                    },
                }
            },
            ExprKind::Lambda { .. } => {
                Return(Data::Function(Function::Closure(thunk.capture(self.units))))
            },
            ExprKind::Where { body, definitions } => {
                let env = self.heap.recursive(self.units, thunk, definitions);
                Eval(Thunk {
                    env,
                    ..child(*body)
                })
            },
            ExprKind::Record(fields) => {
                let fields: Arc<[_]> = fields
                    .iter()
                    .map(|field| {
                        let value = self.heap.delay(self.units, child(field.value));
                        (field.name.normalized.clone(), value)
                    })
                    .collect();
                self.heap.allocated_buffer(size_of_val(&*fields));
                Return(Data::Record(Record::new(self.heap.collection_id(), fields)))
            },
            ExprKind::List(items) => {
                let items: Arc<[_]> = items
                    .iter()
                    .map(|&id| self.heap.delay(self.units, child(id)))
                    .collect();
                self.heap.allocated_buffer(size_of_val(&*items));
                Return(Data::List(List::stored(self.heap.collection_id(), items)))
            },
            ExprKind::Prefix { op, operand } => {
                let operand = child(*operand);
                let frame = match op {
                    UnaryOp::Arcanum => {
                        let payload = self.heap.delay(self.units, operand);
                        return Ok(Return(Data::Arcanum(self.heap.arcanum(payload))));
                    },
                    UnaryOp::Negate => Frame::Negate(site),
                    UnaryOp::Not => Frame::Not(site),
                    UnaryOp::Decipher => Frame::Decipher(site),
                };
                self.stack.push(frame);
                Eval(operand)
            },
            ExprKind::Binary { op, left, right } => {
                self.stack.push(Frame::Binary(site, *op, child(*right)));
                Eval(child(*left))
            },
            ExprKind::Call { callee, .. } => {
                self.stack.push(Frame::Call(Call::Source(thunk)));
                Eval(child(*callee))
            },
            ExprKind::If {
                condition,
                consequent,
                alternative,
            } => {
                self.stack
                    .push(Frame::Branch(site, child(*consequent), child(*alternative)));
                Eval(child(*condition))
            },
            ExprKind::FieldAccess { record, name } => {
                self.stack
                    .push(Frame::Select(site, name.normalized.clone()));
                Eval(child(*record))
            },
            ExprKind::Index { collection, index } => {
                self.stack.push(Frame::Collection(site, child(*index)));
                Eval(child(*collection))
            },
        })
    }

    fn resume(&mut self, frame: Frame, data: Data) -> Result<Control, Error> {
        Ok(match frame {
            Frame::Update(update) => {
                self.heap.complete(update, Ok(data.clone()));
                Return(data)
            },
            Frame::Context(..) => Return(data),
            Frame::Branch(site, yes, no) => match data {
                Data::Boolean(test) => Eval(if test { yes } else { no }),
                _ => return Err(self.mismatch(site, "Boolean condition", &data)),
            },
            Frame::Call(call) => self.call(call, data)?,
            Frame::Native(site, step) => self.native(site, step, data)?,
            Frame::Select(site, name) => {
                let Data::Record(fields) = data else {
                    return Err(self.mismatch(site, "record", &data));
                };
                self.select(site, fields, &name)?
            },
            Frame::Collection(site, index) => {
                let Data::List(list) = data else {
                    return Err(self.mismatch(site, "list", &data));
                };
                self.stack.push(Frame::Index(site, list));
                Eval(index)
            },
            Frame::Index(site, list) => self.index(site, list, data)?,
            Frame::Negate(site) => {
                let n = self.number(site, data)?.negated();
                self.heap.allocated_buffer(n.storage_bytes());
                Return(Data::Number(n))
            },
            Frame::Not(site) => match data {
                Data::Boolean(value) => Return(Data::Boolean(!value)),
                _ => return Err(self.mismatch(site, "Boolean operand", &data)),
            },
            Frame::Decipher(site) => match data {
                Data::Arcanum(value) => {
                    self.demand_from(site, value.payload(), "payload demanded here")
                },
                _ => return Err(self.mismatch(site, "Arcanum", &data)),
            },
            Frame::Binary(site, op, right) => self.binary(site, op, data, right)?,
            Frame::Boolean(site) => match data {
                Data::Boolean(_) => Return(data),
                _ => return Err(self.mismatch(site, "Boolean operand", &data)),
            },
            Frame::Arithmetic(site, op, left) => {
                let right = self.number(site, data)?;
                let result = left.arithmetic(op, &right).map_err(|message| {
                    self.units.error(site, ErrorKind::DivisionByZero, message)
                })?;
                self.heap.allocated_buffer(result.storage_bytes());
                Return(Data::Number(result))
            },
            Frame::Order(site, compare, left) => {
                let right = self.number(site, data)?;
                Return(Data::Boolean(compare(&left, &right)))
            },
            Frame::CompareLeft(comparison, right) => {
                self.stack.push(Frame::CompareRight(comparison, data));
                Demand(right)
            },
            Frame::CompareRight(comparison, left) => self.compare(comparison, left, data)?,
        })
    }

    fn call(&mut self, call: Call, callee: Data) -> Result<Control, Error> {
        enum Arguments<'a> {
            Source(Thunk, &'a [ExprId]),
            Index(usize),
        }
        let units = &*self.units;
        let (site, count, arguments) = match call {
            Call::Source(caller) => {
                let ExprKind::Call { arguments, .. } = &units[caller.site].kind else {
                    unreachable!("call frame points to a call")
                };
                (
                    caller.site,
                    arguments.len(),
                    Arguments::Source(caller, arguments),
                )
            },
            Call::Generated(site, index) => (site, 1, Arguments::Index(index)),
        };
        let Data::Function(function) = callee else {
            return Err(self.mismatch(site, "function", &callee));
        };
        let check = |expected| {
            if count == expected {
                Ok(())
            } else {
                Err(units.error(
                    site,
                    ErrorKind::ArityMismatch,
                    format!("argument count mismatch (expected {expected}, got {count})"),
                ))
            }
        };
        // Delay source arguments in the caller's environment. An index
        // exists only when its element is actually demanded.
        let mut argument = |i: usize| match arguments {
            Arguments::Source(caller, exprs) => self.heap.delay(units, caller.child(exprs[i])),
            Arguments::Index(index) => self.heap.ready(site, Data::Number(Number::natural(index))),
        };
        match function {
            Function::Native(id) => {
                check(native::arity(id))?;
                let first = argument(0);
                let second = (count == 2).then(|| argument(1));
                let step = native::Step::First(id, second);
                Ok(self.native_demand(site, step, first))
            },
            Function::Closure(closure) => {
                let ExprKind::Lambda { parameters, body } = &units[closure.site].kind else {
                    unreachable!("closure points to a lambda")
                };
                check(parameters.len())?;
                let bindings = heap::Bindings::new((0..count).map(argument));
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
        }
    }

    fn mismatch(&self, site: Site, expected: &str, actual: &Data) -> Error {
        self.units.error(
            site,
            ErrorKind::TypeMismatch,
            format!("expected {expected}, found {}", actual.kind()),
        )
    }

    fn number(&self, site: Site, data: Data) -> Result<Number, Error> {
        match data {
            Data::Number(number) => Ok(number),
            _ => Err(self.mismatch(site, "number", &data)),
        }
    }

    fn select(&mut self, site: Site, fields: Record, name: &str) -> Result<Control, Error> {
        let field = fields.get(name).ok_or_else(|| {
            self.units.error(
                site,
                ErrorKind::MissingField,
                format!("record has no field '{name}'"),
            )
        })?;
        Ok(self.demand_from(site, field, "field selected here"))
    }

    fn index(&mut self, site: Site, list: List, data: Data) -> Result<Control, Error> {
        let index = self.number(site, data)?;
        if !index.is_nonnegative_integer() {
            return Err(self.units.error(
                site,
                ErrorKind::InvalidIndex,
                "list index must be a nonnegative integer",
            ));
        }
        let value = index.as_usize().and_then(|i| list.get(i)).ok_or_else(|| {
            self.units.error(
                site,
                ErrorKind::IndexOutOfBounds,
                format!("index {index} outside list of length {}", list.len()),
            )
        })?;
        Ok(self.demand_from(site, value, "element selected here"))
    }

    fn binary(
        &mut self,
        site: Site,
        op: BinaryOp,
        left: Data,
        right: Thunk,
    ) -> Result<Control, Error> {
        use BinaryOp::*;

        let number = |data| self.number(site, data);
        let frame = match op {
            And | Or => {
                let Data::Boolean(value) = left else {
                    return Err(self.mismatch(site, "Boolean operand", &left));
                };
                if matches!((op, value), (And, false) | (Or, true)) {
                    return Ok(Return(left));
                }
                Frame::Boolean(site)
            },
            Equal | NotEqual => Frame::CompareRight(Comparison::new(site, op == NotEqual), left),
            Add => Frame::Arithmetic(site, Arithmetic::Add, number(left)?),
            Subtract => Frame::Arithmetic(site, Arithmetic::Subtract, number(left)?),
            Multiply => Frame::Arithmetic(site, Arithmetic::Multiply, number(left)?),
            Divide => Frame::Arithmetic(site, Arithmetic::Divide, number(left)?),
            Remainder => Frame::Arithmetic(site, Arithmetic::Remainder, number(left)?),
            Less => Frame::Order(site, Number::lt, number(left)?),
            LessEqual => Frame::Order(site, Number::le, number(left)?),
            Greater => Frame::Order(site, Number::gt, number(left)?),
            GreaterEqual => Frame::Order(site, Number::ge, number(left)?),
        };
        self.stack.push(frame);
        Ok(Eval(right))
    }
}

impl Trace for Control {
    fn trace(&self, marker: &mut Marker) {
        match self {
            Eval(thunk) => thunk.trace(marker),
            Demand(value) => value.trace(marker),
            Return(data) => data.trace(marker),
        }
    }
}

impl Trace for Frame {
    fn trace(&self, marker: &mut Marker) {
        match self {
            // Updates are weak and considered after tracing the stack.
            Self::Update(_) => {},
            Self::Branch(_, yes, no) => {
                yes.trace(marker);
                no.trace(marker);
            },
            Self::Call(Call::Source(thunk))
            | Self::Collection(_, thunk)
            | Self::Binary(_, _, thunk) => thunk.trace(marker),
            Self::Native(_, step) => step.trace(marker),
            Self::Index(_, list) => list.trace(marker),
            Self::CompareLeft(comparison, right) => {
                comparison.trace(marker);
                right.trace(marker);
            },
            Self::CompareRight(comparison, left) => {
                comparison.trace(marker);
                left.trace(marker);
            },
            Self::Context(_, _)
            | Self::Call(Call::Generated(_, _))
            | Self::Select(_, _)
            | Self::Negate(_)
            | Self::Not(_)
            | Self::Decipher(_)
            | Self::Boolean(_) => {},
            Self::Arithmetic(_, _, n) | Self::Order(_, _, n) => n.trace(marker),
        }
    }
}

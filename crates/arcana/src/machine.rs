//! One observation runs an explicit stack of demands and continuations.
//! The stack is empty between requests. The heap survives success and failure.

mod bindings;
mod budget;
mod call;
mod equality;
mod native;

use arcana_computation::{Action, Arithmetic, CodeId, Continuation, Form, Order};
use arcana_resolver::Target;

use crate::heap::{self, Env, Heap, Marker, Task, Trace, Update};
use crate::units::{Site, UnitId, Units};
use crate::value::{Data, Function};
use crate::{Error, ErrorKind, Handle, List, Number, Record};
use bindings::Bindings;
use call::Call;
use equality::Comparison;

enum Control {
    Eval(UnitId, CodeId, Env),
    Demand(Handle),
    Return(Data),
}

use Control::{Demand, Eval, Return};

enum Frame {
    // The write is weak. The call site survives even if its target dies.
    Update { target: Update, call: Option<Site> },
    Context(Site, &'static str),
    Continue(Site, Env, Continuation),
    Generate(Site, usize),
    Native(Site, native::Step),
    Index(Site, List),
    Boolean(Site),
    Arithmetic(Site, Arithmetic, Number),
    Order(Site, Order, Number),
    CompareLeft(Box<Comparison>, Handle),
    CompareRight(Box<Comparison>, Data),
}

// Reuse storage across observations. No pending frame may escape a run.
#[derive(Default)]
pub(crate) struct Stack(Vec<Frame>);

struct Machine<'a> {
    units: &'a mut Units,
    heap: &'a mut Heap,
    stack: &'a mut Vec<Frame>,
}

impl Stack {
    pub fn observe(
        &mut self,
        units: &mut Units,
        heap: &mut Heap,
        handle: Handle,
        budget: Option<&mut usize>,
    ) -> Result<Option<Data>, Error> {
        debug_assert!(self.0.is_empty());
        let mut machine = Machine {
            units,
            heap,
            stack: &mut self.0,
        };
        let result = machine
            .run(handle, budget)
            .map_err(|error| machine.unwind(error));
        debug_assert!(self.0.is_empty());
        result
    }
}

impl Machine<'_> {
    fn unwind(&mut self, mut error: Error) -> Error {
        // A shared computation caches the path starting at that computation.
        // Only after its update do we attach the requesting unit's context.
        while let Some(frame) = self.stack.pop() {
            match frame {
                Frame::Update { target, call } => {
                    if let Some(site) = call {
                        error = self.units.delayed_call(error, site);
                    }
                    self.heap.complete(target, Err(error.clone()));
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
    fn demand_from(&mut self, site: Site, handle: Handle, message: &'static str) -> Control {
        if site.unit != self.heap.site(handle).unit {
            self.stack.push(Frame::Context(site, message));
        }
        Demand(handle)
    }

    fn run(&mut self, root: Handle, mut budget: Option<&mut usize>) -> Result<Option<Data>, Error> {
        let mut next = Demand(root);
        loop {
            let stats = &mut self.heap.statistics;
            stats.peak_stack_depth = stats.peak_stack_depth.max(self.stack.len());
            if let Some(remaining) = budget.as_deref_mut()
                && !budget::spend(remaining, self.units, &next, self.stack.last())
            {
                // Exhaustion is a consumer decision. Never cache it as a failure.
                while let Some(frame) = self.stack.pop() {
                    if let Frame::Update { target, .. } = frame {
                        self.heap.cancel(target);
                    }
                }
                return Ok(None);
            }
            // No Rust local holds an unregistered temporary across this
            // boundary. Never collect in the middle of a transition.
            if self.heap.due() {
                self.heap.collect(|marker| {
                    next.trace(marker);
                    marker.stack(self.stack);
                    self.stack.iter_mut().filter_map(|frame| match frame {
                        Frame::Update { target, .. } => Some(target),
                        _ => None,
                    })
                });
            }
            let stats = &mut self.heap.statistics;
            stats.steps = stats.steps.saturating_add(1);
            next = match next {
                Demand(value) => self.demand(value)?,
                Eval(unit, code, env) => self.eval(unit, code, env)?,
                Return(data) => match self.stack.pop() {
                    None => return Ok(Some(data)),
                    Some(frame) => self.resume(frame, data)?,
                },
            };
        }
    }

    fn demand(&mut self, handle: Handle) -> Result<Control, Error> {
        match self.heap.demand(handle) {
            heap::Demand::Ready(result) => result.map(Return),
            heap::Demand::Cycle(site) => Err(self.units.error(
                site,
                ErrorKind::CyclicDemand,
                "cyclic demand for an unfinished computation",
            )),
            heap::Demand::Start(site, Task::Generate(generator, index), target) => {
                // The element has the generation site's origin but does
                // not execute the source call that constructed the list.
                self.stack.push(Frame::Update { target, call: None });
                self.stack.push(Frame::Generate(site, index));
                Ok(self.demand_from(site, generator, "generator demanded here"))
            },
            heap::Demand::Start(site, Task::Expression(code, env), target) => {
                let call = self.units[site].is_call.then_some(site);
                self.stack.push(Frame::Update { target, call });
                Ok(Eval(site.unit, code, env))
            },
        }
    }

    fn eval(&mut self, unit: UnitId, id: CodeId, env: Env) -> Result<Control, Error> {
        let bindings = Bindings::new(self.units, unit, env);
        let code = &self.units[unit][id];
        let site = Site {
            unit,
            id: code.site,
        };
        Ok(match &code.action {
            Action::Return(form) => {
                let data = match form {
                    Form::Null => Data::Null,
                    Form::Boolean(value) => Data::Boolean(*value),
                    Form::Integer(digits) => self
                        .heap
                        .computed_number(Number::literal(self.units[unit].text(digits))),
                    Form::String(value) => Data::String(value.clone()),
                    Form::Function(lambda) => Data::Function(Function::Closure {
                        unit,
                        lambda: lambda.clone(),
                        env: bindings.capture(self.heap, lambda.captures),
                    }),
                    Form::Record(fields) => {
                        let fields = fields
                            .iter()
                            .map(|(name, operand)| {
                                let value = bindings.handle(self.heap, *operand);
                                (name.clone(), value)
                            })
                            .collect();
                        Data::Record(self.heap.record(fields))
                    },
                    Form::List(items) => {
                        let items = items
                            .iter()
                            .map(|&item| bindings.handle(self.heap, item))
                            .collect();
                        Data::List(self.heap.list(items))
                    },
                    Form::Arcanum(operand) => {
                        let payload = bindings.handle(self.heap, *operand);
                        Data::Arcanum(self.heap.arcanum(payload))
                    },
                };
                Return(data)
            },
            Action::Force(local) => {
                let value = self.heap.handle(self.heap.binding(env, *local));
                self.demand_from(site, value, "binding demanded here")
            },
            Action::Load { content } => match self.units.resolve(site, content.clone())? {
                Target::Native(id) => Return(Data::Function(Function::Native(id))),
                Target::File(path) => {
                    self.stack.push(Frame::Context(site, "referenced here"));
                    let target = self.units.file(path)?;
                    Demand(self.heap.root(target, self.units[target].root()))
                },
            },
            Action::LetRec {
                definitions,
                body,
                save,
            } => {
                let env = bindings.recursive(self.heap, definitions, *save);
                Eval(unit, *body, env)
            },
            Action::Eval { first, save, then } => {
                let saved = bindings.capture(self.heap, *save);
                self.stack.push(Frame::Continue(site, saved, then.clone()));
                Eval(unit, *first, env)
            },
        })
    }

    // A static continuation has the first outer value and the saved
    // locals. Work that needs another value leaves a dynamic frame.
    fn proceed(
        &mut self,
        site: Site,
        env: Env,
        then: Continuation,
        data: Data,
    ) -> Result<Control, Error> {
        let eval = |code| Eval(site.unit, code, env);
        Ok(match then {
            Continuation::Apply(args) => self.call(Call::Source(site, env, args), data)?,
            Continuation::Branch { yes, no } => match data {
                Data::Boolean(test) => eval(if test { yes } else { no }),
                _ => return Err(self.mismatch(site, "Boolean condition", &data)),
            },
            Continuation::Select(name) => {
                let Data::Record(fields) = data else {
                    return Err(self.mismatch(site, "record", &data));
                };
                self.select(site, fields.get_normalized(&name), &name)?
            },
            Continuation::Index(index) => {
                let Data::List(list) = data else {
                    return Err(self.mismatch(site, "list", &data));
                };
                self.stack.push(Frame::Index(site, list));
                eval(index)
            },
            Continuation::Negate => {
                let n = self.number(site, data)?.negated();
                Return(self.heap.computed_number(n))
            },
            Continuation::Not => match data {
                Data::Boolean(value) => Return(Data::Boolean(!value)),
                _ => return Err(self.mismatch(site, "Boolean operand", &data)),
            },
            Continuation::Decipher => match data {
                Data::Arcanum(value) => {
                    self.demand_from(site, value.payload(), "payload demanded here")
                },
                _ => return Err(self.mismatch(site, "Arcanum", &data)),
            },
            Continuation::ShortCircuit { stop_on, right } => {
                let Data::Boolean(value) = data else {
                    return Err(self.mismatch(site, "Boolean operand", &data));
                };
                if value == stop_on {
                    return Ok(Return(data));
                }
                self.stack.push(Frame::Boolean(site));
                eval(right)
            },
            Continuation::Arithmetic { op, right } => {
                let left = self.number(site, data)?;
                self.stack.push(Frame::Arithmetic(site, op, left));
                eval(right)
            },
            Continuation::Order { op, right } => {
                let left = self.number(site, data)?;
                self.stack.push(Frame::Order(site, op, left));
                eval(right)
            },
            Continuation::Equal { negate, right } => {
                self.stack
                    .push(Frame::CompareRight(Comparison::new(site, negate), data));
                eval(right)
            },
        })
    }

    fn resume(&mut self, frame: Frame, data: Data) -> Result<Control, Error> {
        Ok(match frame {
            Frame::Update { target, .. } => {
                self.heap.complete(target, Ok(data.clone()));
                Return(data)
            },
            Frame::Context(..) => Return(data),
            Frame::Continue(site, env, then) => self.proceed(site, env, then, data)?,
            Frame::Generate(site, index) => self.call(Call::Generated(site, index), data)?,
            Frame::Native(site, step) => self.native(site, step, data)?,
            Frame::Index(site, list) => self.index(site, list, data)?,
            Frame::Boolean(site) => match data {
                Data::Boolean(_) => Return(data),
                _ => return Err(self.mismatch(site, "Boolean operand", &data)),
            },
            Frame::Arithmetic(site, op, left) => {
                let right = self.number(site, data)?;
                let result = left.arithmetic(op, &right).map_err(|message| {
                    self.units.error(site, ErrorKind::DivisionByZero, message)
                })?;
                Return(self.heap.computed_number(result))
            },
            Frame::Order(site, op, left) => {
                let right = self.number(site, data)?;
                Return(Data::Boolean(match op {
                    Order::Less => left < right,
                    Order::LessEqual => left <= right,
                    Order::Greater => left > right,
                    Order::GreaterEqual => left >= right,
                }))
            },
            Frame::CompareLeft(comparison, right) => {
                self.stack.push(Frame::CompareRight(comparison, data));
                Demand(right)
            },
            Frame::CompareRight(comparison, left) => self.compare(comparison, left, data)?,
        })
    }

    fn mismatch(&self, site: Site, expected: &str, actual: &Data) -> Error {
        self.units.error(
            site,
            ErrorKind::TypeMismatch,
            format!("expected {expected}, found {}", actual.kind().label()),
        )
    }

    fn number(&self, site: Site, data: Data) -> Result<Number, Error> {
        match data {
            Data::Number(number) => Ok(number),
            _ => Err(self.mismatch(site, "number", &data)),
        }
    }

    fn select(&mut self, site: Site, field: Option<Handle>, name: &str) -> Result<Control, Error> {
        let field = field.ok_or_else(|| {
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
}

impl Trace for Control {
    fn trace(&self, marker: &mut Marker) {
        match self {
            Eval(_, _, env) => env.trace(marker),
            Demand(value) => value.trace(marker),
            Return(data) => data.trace(marker),
        }
    }
}

impl Trace for Frame {
    fn trace(&self, marker: &mut Marker) {
        match self {
            // Updates are weak and considered after tracing the stack.
            Self::Update { .. } => {},
            Self::Continue(_, env, _) => env.trace(marker),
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
            Self::Context(_, _) | Self::Generate(_, _) | Self::Boolean(_) => {},
            Self::Arithmetic(_, _, n) | Self::Order(_, _, n) => n.trace(marker),
        }
    }
}

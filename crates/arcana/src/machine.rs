//! One observation runs an explicit stack of demands and continuations.
//! The stack is local to this request. The heap survives success and failure.

mod equality;

use std::sync::Arc;

use arcana_ir::{BinaryOp, ExprKind, UnaryOp};
use num_bigint::Sign;
use num_traits::ToPrimitive;

use crate::heap::{Cell, Data, Heap, Thunk};
use crate::units::{Site, Units};
use crate::{Error, ErrorKind, List, Number, Record, Value, View};
use equality::Comparison;

enum Control {
    Eval(Thunk),
    Demand(Value),
    Return(Data),
}

use Control::{Demand, Eval, Return};

enum Frame {
    Update(Value),
    Branch(Site, Thunk, Thunk),
    Call(Thunk),
    Select(Site, Arc<str>),
    Collection(Site, Thunk),
    Index(Site, List),
    Unary(Site, UnaryOp),
    Binary(Site, BinaryOp, Thunk),
    Boolean(Site),
    Numeric(Site, BinaryOp, Number),
    CompareLeft(Box<Comparison>, Value),
    CompareRight(Box<Comparison>, Data),
}

struct Machine<'a> {
    units: &'a mut Units,
    heap: &'a mut Heap,
    stack: Vec<Frame>,
}

pub(crate) fn observe(units: &mut Units, heap: &mut Heap, value: Value) -> Result<View, Error> {
    let mut machine = Machine {
        units,
        heap,
        stack: Vec::new(),
    };
    match machine.run(value) {
        Ok(data) => Ok(data.view()),
        Err(error) => {
            // Only pending updates depend on this failure. Previously
            // completed computations retain their own successful results.
            for frame in machine.stack {
                if let Frame::Update(value) = frame {
                    machine.heap[value] = Cell::Ready(Err(error.clone()));
                }
            }
            Err(error)
        },
    }
}

impl Machine<'_> {
    fn run(&mut self, root: Value) -> Result<Data, Error> {
        let mut next = Demand(root);
        loop {
            next = match next {
                Demand(value) => self.demand(value)?,
                Eval(thunk) => self.eval(thunk)?,
                Return(data) => match self.stack.pop() {
                    None => return Ok(data),
                    Some(frame) => self.resume(frame, data)?,
                },
            };
        }
    }

    fn demand(&mut self, value: Value) -> Result<Control, Error> {
        match &self.heap[value] {
            Cell::Ready(result) => result.clone().map(Return),
            Cell::Evaluating(site) => Err(self.units.error(
                *site,
                ErrorKind::CyclicDemand,
                "cyclic demand for an unfinished computation",
            )),
            Cell::Suspended(thunk) => {
                let thunk = *thunk;
                self.heap[value] = Cell::Evaluating(thunk.site);
                self.stack.push(Frame::Update(value));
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
            ExprKind::Integer => Return(Data::Number(Number::literal(unit.text(&expr.range)))),
            ExprKind::String(value) => Return(Data::String(value.clone())),
            ExprKind::Reference(id) => Demand(self.heap.lookup(env, *id)),
            ExprKind::SourceRef { content_range } => {
                let target = self.units.reference(site, content_range.clone())?;
                Demand(self.heap.root(target))
            },
            ExprKind::Lambda { .. } => Return(Data::Function(thunk)),
            ExprKind::Where { body, definitions } => {
                let env = self.heap.recursive(unit, thunk, definitions);
                Eval(Thunk {
                    env,
                    ..child(*body)
                })
            },
            ExprKind::Record(fields) => {
                let fields = fields
                    .iter()
                    .map(|field| {
                        let value = self.heap.delay(unit, child(field.value));
                        (field.name.normalized.clone(), value)
                    })
                    .collect();
                Return(Data::Record(self.heap.collection_id(), Record(fields)))
            },
            ExprKind::List(items) => {
                let items = items
                    .iter()
                    .map(|&id| self.heap.delay(unit, child(id)))
                    .collect();
                Return(Data::List(self.heap.collection_id(), List(items)))
            },
            ExprKind::Prefix {
                op: UnaryOp::Arcanum,
                operand,
            } => {
                let payload = self.heap.delay(unit, child(*operand));
                Return(Data::Arcanum(self.heap.arcanum(payload)))
            },
            ExprKind::Prefix { op, operand } => {
                self.stack.push(Frame::Unary(site, *op));
                Eval(child(*operand))
            },
            ExprKind::Binary { op, left, right } => {
                self.stack.push(Frame::Binary(site, *op, child(*right)));
                Eval(child(*left))
            },
            ExprKind::Call { callee, .. } => {
                self.stack.push(Frame::Call(thunk));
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
            Frame::Update(value) => {
                self.heap[value] = Cell::Ready(Ok(data.clone()));
                Return(data)
            },
            Frame::Branch(site, yes, no) => match data {
                Data::Boolean(test) => Eval(if test { yes } else { no }),
                _ => return Err(self.mismatch(site, "Boolean condition", &data)),
            },
            Frame::Call(caller) => match data {
                Data::Function(closure) => self.call(caller, closure)?,
                _ => return Err(self.mismatch(caller.site, "function", &data)),
            },
            Frame::Select(site, name) => {
                let Data::Record(_, fields) = data else {
                    return Err(self.mismatch(site, "record", &data));
                };
                let field = fields.get(&name).ok_or_else(|| {
                    self.units.error(
                        site,
                        ErrorKind::MissingField,
                        format!("record has no field '{name}'"),
                    )
                })?;
                Demand(field)
            },
            Frame::Collection(site, index) => {
                let Data::List(_, list) = data else {
                    return Err(self.mismatch(site, "list", &data));
                };
                self.stack.push(Frame::Index(site, list));
                Eval(index)
            },
            Frame::Index(site, list) => self.index(site, list, data)?,
            Frame::Unary(site, op) => self.unary(site, op, data)?,
            Frame::Binary(site, op, right) => self.binary(site, op, data, right)?,
            Frame::Boolean(site) => match data {
                Data::Boolean(_) => Return(data),
                _ => return Err(self.mismatch(site, "Boolean operand", &data)),
            },
            Frame::Numeric(site, op, left) => match data {
                Data::Number(right) => self.numeric(site, op, left, right)?,
                _ => return Err(self.mismatch(site, "number", &data)),
            },
            Frame::CompareLeft(comparison, right) => {
                self.stack.push(Frame::CompareRight(comparison, data));
                Demand(right)
            },
            Frame::CompareRight(comparison, left) => self.compare(comparison, left, data)?,
        })
    }

    fn call(&mut self, caller: Thunk, closure: Thunk) -> Result<Control, Error> {
        let from = &self.units[caller.site.unit];
        let to = &self.units[closure.site.unit];
        let ExprKind::Call { arguments, .. } = &from[caller.site.expr].kind else {
            unreachable!("call frame points to a call")
        };
        let ExprKind::Lambda { parameters, body } = &to[closure.site.expr].kind else {
            unreachable!("closure points to a lambda")
        };
        if arguments.len() != parameters.len() {
            return Err(self.units.error(
                caller.site,
                ErrorKind::ArityMismatch,
                format!(
                    "argument count mismatch (expected {}, got {})",
                    parameters.len(),
                    arguments.len()
                ),
            ));
        }
        // Argument expressions belong to the caller. The bindings and
        // function body belong to the closure's unit and lexical environment.
        let bindings = parameters
            .iter()
            .zip(arguments)
            .map(|(&id, &argument)| (id, self.heap.delay(from, caller.child(argument))))
            .collect();
        let env = self.heap.extend(closure.env, bindings);
        Ok(Eval(Thunk {
            env,
            ..closure.child(*body)
        }))
    }

    fn mismatch(&self, site: Site, expected: &str, actual: &Data) -> Error {
        self.units.error(
            site,
            ErrorKind::TypeMismatch,
            format!("expected {expected}, found {}", actual.kind()),
        )
    }

    fn index(&self, site: Site, list: List, data: Data) -> Result<Control, Error> {
        let Data::Number(index) = data else {
            return Err(self.mismatch(site, "number", &data));
        };
        if !index.is_integer() || index.numerator().sign() == Sign::Minus {
            return Err(self.units.error(
                site,
                ErrorKind::InvalidIndex,
                "list index must be a nonnegative integer",
            ));
        }
        let value = index
            .numerator()
            .to_usize()
            .and_then(|i| list.get(i))
            .ok_or_else(|| {
                self.units.error(
                    site,
                    ErrorKind::IndexOutOfBounds,
                    format!("index {index} outside list of length {}", list.len()),
                )
            })?;
        Ok(Demand(value))
    }

    fn unary(&self, site: Site, op: UnaryOp, data: Data) -> Result<Control, Error> {
        match (op, data) {
            (UnaryOp::Negate, Data::Number(n)) => Ok(Return(Data::Number(n.negated()))),
            (UnaryOp::Not, Data::Boolean(value)) => Ok(Return(Data::Boolean(!value))),
            (UnaryOp::Decipher, Data::Arcanum(value)) => Ok(Demand(value.payload())),
            (UnaryOp::Negate, other) => Err(self.mismatch(site, "number", &other)),
            (UnaryOp::Not, other) => Err(self.mismatch(site, "Boolean operand", &other)),
            (UnaryOp::Decipher, other) => Err(self.mismatch(site, "Arcanum", &other)),
            (UnaryOp::Arcanum, _) => unreachable!("construction leaves its operand deferred"),
        }
    }

    fn binary(
        &mut self,
        site: Site,
        op: BinaryOp,
        left: Data,
        right: Thunk,
    ) -> Result<Control, Error> {
        let frame = match op {
            BinaryOp::And | BinaryOp::Or => {
                let Data::Boolean(value) = left else {
                    return Err(self.mismatch(site, "Boolean operand", &left));
                };
                if matches!((op, value), (BinaryOp::And, false) | (BinaryOp::Or, true)) {
                    return Ok(Return(left));
                }
                Frame::Boolean(site)
            },
            BinaryOp::Equal | BinaryOp::NotEqual => {
                Frame::CompareRight(Comparison::new(site, op == BinaryOp::NotEqual), left)
            },
            _ => {
                let Data::Number(number) = left else {
                    return Err(self.mismatch(site, "number", &left));
                };
                Frame::Numeric(site, op, number)
            },
        };
        self.stack.push(frame);
        Ok(Eval(right))
    }

    fn numeric(
        &self,
        site: Site,
        op: BinaryOp,
        left: Number,
        right: Number,
    ) -> Result<Control, Error> {
        let result = match op {
            BinaryOp::Less => Data::Boolean(left < right),
            BinaryOp::LessEqual => Data::Boolean(left <= right),
            BinaryOp::Greater => Data::Boolean(left > right),
            BinaryOp::GreaterEqual => Data::Boolean(left >= right),
            _ => Data::Number(left.arithmetic(op, &right).ok_or_else(|| {
                let message = if op == BinaryOp::Remainder {
                    "remainder by zero"
                } else {
                    "division by zero"
                };
                self.units.error(site, ErrorKind::DivisionByZero, message)
            })?),
        };
        Ok(Return(result))
    }
}

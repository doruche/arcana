//! Visit declarations before their uses, emit code after its children.
//! Never follow a reference to a definition while lowering.

use std::collections::HashMap;
use std::sync::Arc;

use arcana_ir::{self as bound, BinaryOp, BindingId, BindingKind, ExprId, ExprKind, UnaryOp};

use super::captures;
use super::{
    Action, Arguments, Arithmetic, Capture, CodeId, Computation, Continuation, Form, Local,
    Operand, Order, SiteId, SourceSite, Template, Unit,
};

/// Lower a bound unit without evaluating expressions or resolving files.
/// The result is independent of the input tables and shares their source.
pub fn lower(input: &bound::Unit) -> Unit {
    let mut compiler = Compiler {
        input,
        sites: Vec::new(),
        locals: HashMap::new(),
        uses: captures::Builder::new(input.expressions().len() + input.bindings().len()),
        pending: HashMap::new(),
        code: Vec::new(),
    };
    let mut stack = vec![Visit::Enter(input.root())];
    while let Some(visit) = stack.pop() {
        match visit {
            Visit::Enter(origin) => {
                let operation = select(input, origin);
                stack.push(Visit::Exit {
                    origin,
                    operation,
                    start: compiler.uses.position(),
                });
                let first = stack.len();
                compiler.enter(operation, |child| stack.push(Visit::Enter(child)));
                stack[first..].reverse();
            },
            Visit::Exit {
                origin,
                operation,
                start,
            } => {
                let captures = compiler.uses.plan(start);
                let action = compiler.action(operation, captures);
                compiler.pending.insert(
                    origin,
                    Pending {
                        operation,
                        action,
                        captures,
                        end: compiler.uses.position(),
                    },
                );
            },
        }
    }
    let root = compiler.delay(input.root());
    debug_assert!(compiler.pending.is_empty());
    Unit {
        source: input.source().clone(),
        root,
        code: compiler.code,
        sites: compiler.sites,
        uses: compiler.uses.finish(),
    }
}

enum Visit {
    Enter(ExprId),
    Exit {
        origin: ExprId,
        operation: ExprId,
        start: usize,
    },
}

// The entire source has already been checked. Select before indexing
// lexical reads so every enclosing projection sees the surviving uses.
fn select(input: &bound::Unit, mut id: ExprId) -> ExprId {
    while let ExprKind::If {
        condition,
        consequent,
        alternative,
    } = input[id].kind
        && let ExprKind::Boolean(test) = input[condition].kind
    {
        id = if test { consequent } else { alternative };
    }
    id
}

// A reference can become either a force or a reused operand. Wait for
// the enclosing operation to decide before giving it a code ID.
struct Pending {
    operation: ExprId,
    action: Action,
    captures: Capture,
    end: usize,
}

struct Compiler<'a> {
    input: &'a bound::Unit,
    sites: Vec<SourceSite>,
    locals: HashMap<BindingId, Local>,
    uses: captures::Builder,
    pending: HashMap<ExprId, Pending>,
    code: Vec<Computation>,
}

fn definition(unit: &bound::Unit, id: BindingId) -> ExprId {
    let BindingKind::Definition { value } = unit[id].kind else {
        unreachable!("where introduces definitions")
    };
    value
}

impl Compiler<'_> {
    fn enter(&mut self, id: ExprId, mut child: impl FnMut(ExprId)) {
        use ExprKind::*;

        let unit = self.input;
        match &unit[id].kind {
            Null | Boolean(_) | Integer | String(_) | SourceRef { .. } => {},
            Reference(id) => self.uses.read(self.locals[id]),
            Lambda { parameters, body } => {
                for &id in parameters {
                    self.locals.insert(id, self.uses.declare());
                }
                child(*body);
            },
            Where { definitions, body } => {
                for &id in definitions {
                    self.locals.insert(id, self.uses.declare());
                }
                child(*body);
                for &id in definitions {
                    child(definition(unit, id));
                }
            },
            List(items) => items.iter().copied().for_each(child),
            Record(fields) => fields.iter().for_each(|field| child(field.value)),
            Prefix { operand, .. } => child(*operand),
            FieldAccess { record, .. } => child(*record),
            Binary { left, right, .. } => {
                child(*left);
                child(*right);
            },
            Index { collection, index } => {
                child(*collection);
                child(*index);
            },
            Call { callee, arguments } => {
                child(*callee);
                arguments.iter().copied().for_each(child);
            },
            If {
                condition,
                consequent,
                alternative,
            } => {
                child(*condition);
                child(*consequent);
                child(*alternative);
            },
        }
    }

    fn site(&mut self, id: ExprId) -> SiteId {
        let site = SiteId(self.sites.len());
        self.sites.push(SourceSite {
            range: self.input[id].range.clone(),
            is_call: matches!(self.input[id].kind, ExprKind::Call { .. }),
        });
        site
    }

    fn emit(&mut self, id: ExprId) -> CodeId {
        let Pending {
            operation, action, ..
        } = self.pending.remove(&id).expect("lowered child");
        let site = self.site(operation);
        let code = CodeId(self.code.len());
        self.code.push(Computation {
            site,
            template_captures: captures::templates(&action),
            action,
        });
        code
    }

    fn delay(&mut self, id: ExprId) -> Template {
        let Pending {
            operation,
            captures,
            ..
        } = self.pending[&id];
        let code = self.emit(id);
        let origin = if operation == id {
            self.code[code.0].site
        } else {
            self.site(id)
        };
        Template {
            origin,
            code,
            captures,
        }
    }

    fn operand(&mut self, id: ExprId) -> Operand {
        // Forward only a bare reference in the original operand position.
        if let ExprKind::Reference(binding) = self.input[id].kind {
            self.pending.remove(&id);
            Operand::Reuse(self.locals[&binding])
        } else {
            Operand::Delay(self.delay(id))
        }
    }

    fn eval(&mut self, first: ExprId, then: Continuation) -> Action {
        // Only reads after the first input can belong to the continuation.
        let save = self.uses.plan(self.pending[&first].end);
        Action::Eval {
            first: self.emit(first),
            save,
            then,
        }
    }

    fn action(&mut self, id: ExprId, captures: Capture) -> Action {
        use Action::Return;
        use ExprKind::*;

        let input = self.input;
        match &input[id].kind {
            Null => Return(Form::Null),
            Boolean(value) => Return(Form::Boolean(*value)),
            Integer => Return(Form::Integer(input[id].range.clone())),
            String(value) => Return(Form::String(value.clone())),
            SourceRef { content_range } => Action::Load {
                content: content_range.clone(),
            },
            Reference(id) => Action::Force(self.locals[id]),
            List(items) => Return(Form::List(
                items.iter().map(|&id| self.operand(id)).collect(),
            )),
            Record(fields) => Return(Form::Record(
                fields
                    .iter()
                    .map(|field| (field.name.normalized.clone(), self.operand(field.value)))
                    .collect(),
            )),
            Lambda { parameters, body } => {
                // Only the locals free in the whole lambda are captured.
                Return(Form::Function(Arc::new(super::Lambda {
                    parameters: parameters.iter().map(|id| self.locals[id]).collect(),
                    captures,
                    body: self.emit(*body),
                })))
            },
            Where { body, definitions } => Action::LetRec {
                definitions: definitions
                    .iter()
                    .map(|&id| (self.locals[&id], self.delay(definition(input, id))))
                    .collect(),
                save: self.pending[body].captures,
                body: self.emit(*body),
            },
            Prefix { op, operand } => match op {
                UnaryOp::Arcanum => Return(Form::Arcanum(self.operand(*operand))),
                UnaryOp::Negate => self.eval(*operand, Continuation::Negate),
                UnaryOp::Not => self.eval(*operand, Continuation::Not),
                UnaryOp::Decipher => self.eval(*operand, Continuation::Decipher),
            },
            FieldAccess { record, name } => {
                self.eval(*record, Continuation::Select(name.normalized.clone()))
            },
            Index { collection, index } => {
                let index = self.emit(*index);
                self.eval(*collection, Continuation::Index(index))
            },
            Binary { op, left, right } => {
                let right = self.emit(*right);
                self.eval(*left, binary(*op, right))
            },
            Call { callee, arguments } => {
                let args = arguments.iter().map(|&id| self.operand(id)).collect();
                self.eval(*callee, Continuation::Apply(Arc::new(Arguments::new(args))))
            },
            If {
                condition,
                consequent,
                alternative,
            } => {
                let yes = self.emit(*consequent);
                let no = self.emit(*alternative);
                self.eval(*condition, Continuation::Branch { yes, no })
            },
        }
    }
}

fn binary(op: BinaryOp, right: CodeId) -> Continuation {
    use BinaryOp::*;

    let arithmetic = |op| Continuation::Arithmetic { op, right };
    let order = |op| Continuation::Order { op, right };
    match op {
        And | Or => Continuation::ShortCircuit {
            stop_on: op == Or,
            right,
        },
        Equal | NotEqual => Continuation::Equal {
            negate: op == NotEqual,
            right,
        },
        Add => arithmetic(Arithmetic::Add),
        Subtract => arithmetic(Arithmetic::Subtract),
        Multiply => arithmetic(Arithmetic::Multiply),
        Divide => arithmetic(Arithmetic::Divide),
        Remainder => arithmetic(Arithmetic::Remainder),
        Less => order(Order::Less),
        LessEqual => order(Order::LessEqual),
        Greater => order(Order::Greater),
        GreaterEqual => order(Order::GreaterEqual),
    }
}

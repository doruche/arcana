//! Schedule code for the surviving expressions. Each pending job knows
//! which checked occurrence supplies the operation and its source site.

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;

use arcana_bound::{self as bound, BinaryOp, BindingId, BindingKind, ExprId, ExprKind, UnaryOp};

use super::{
    Action, Arguments, Arithmetic, CapturePlan, CodeEntry, CodeId, Continuation, Form, Local,
    Operand, Order, SiteId, SourceSite, Template, Unit,
};

/// Lower a bound unit without evaluating expressions or resolving files.
/// The result is independent of the input tables and shares their source.
pub fn lower(input: &bound::Unit) -> Unit {
    let mut compiler = Compiler {
        input,
        sites: Vec::new(),
        locals: HashMap::new(),
        pending: VecDeque::new(),
        next: 0,
    };
    let mut code = Vec::new();
    let root = compiler.delay(input.root());
    while let Some((operation, site)) = compiler.pending.pop_front() {
        let action = compiler.action(operation);
        code.push(CodeEntry {
            site,
            action,
            capture_count: 0,
        });
    }
    Unit::from_code(input.source().clone(), root, code, compiler.sites)
}

struct Compiler<'a> {
    input: &'a bound::Unit,
    sites: Vec<SourceSite>,
    locals: HashMap<BindingId, Local>,
    pending: VecDeque<(ExprId, SiteId)>,
    next: usize,
}

// Both arms are statically checked. Follow only tests that need no demand.
// The original occurrence still decides forwarding and the handle's origin.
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

fn definition(unit: &bound::Unit, id: BindingId) -> ExprId {
    let BindingKind::Definition { value } = unit[id].kind else {
        unreachable!("where introduces definitions")
    };
    value
}

impl Compiler<'_> {
    fn declare(&mut self, id: BindingId) -> Local {
        let local = Local(self.locals.len());
        self.locals.insert(id, local);
        local
    }

    fn site(&mut self, id: ExprId) -> SiteId {
        let site = SiteId(self.sites.len());
        self.sites.push(SourceSite {
            range: self.input[id].range.clone(),
            is_call: matches!(self.input[id].kind, ExprKind::Call { .. }),
        });
        site
    }

    // Queue order determines code IDs only. A child can run first.
    fn schedule(&mut self, operation: ExprId, site: SiteId) -> CodeId {
        let id = CodeId(self.next);
        self.next += 1;
        self.pending.push_back((operation, site));
        id
    }

    fn emit(&mut self, id: ExprId) -> CodeId {
        let operation = select(self.input, id);
        let site = self.site(operation);
        self.schedule(operation, site)
    }

    fn delay(&mut self, id: ExprId) -> Template {
        let origin = self.site(id);
        let operation = select(self.input, id);
        let site = if operation == id {
            origin
        } else {
            self.site(operation)
        };
        let code = self.schedule(operation, site);
        Template {
            origin,
            code,
            captures: CapturePlan::PENDING,
        }
    }

    fn operand(&mut self, id: ExprId) -> Operand {
        if let ExprKind::Reference(binding) = self.input[id].kind {
            Operand::Reuse(self.locals[&binding])
        } else {
            Operand::Delay(self.delay(id))
        }
    }

    fn action(&mut self, id: ExprId) -> Action {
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
                let parameters = parameters.iter().map(|&id| self.declare(id)).collect();
                Return(Form::Function(Arc::new(super::Lambda {
                    parameters,
                    captures: CapturePlan::PENDING,
                    body: self.emit(*body),
                })))
            },
            Where { body, definitions } => {
                for &id in definitions {
                    self.declare(id);
                }
                Action::LetRec {
                    body: self.emit(*body),
                    definitions: definitions
                        .iter()
                        .map(|&id| (self.locals[&id], self.delay(definition(input, id))))
                        .collect(),
                    save: CapturePlan::PENDING,
                }
            },
            Prefix { op, operand } => match op {
                UnaryOp::Arcanum => Return(Form::Arcanum(self.operand(*operand))),
                UnaryOp::Negate => eval(self.emit(*operand), Continuation::Negate),
                UnaryOp::Not => eval(self.emit(*operand), Continuation::Not),
                UnaryOp::Decipher => eval(self.emit(*operand), Continuation::Decipher),
            },
            FieldAccess { record, name } => eval(
                self.emit(*record),
                Continuation::Select(name.normalized.clone()),
            ),
            Index { collection, index } => eval(
                self.emit(*collection),
                Continuation::Index(self.emit(*index)),
            ),
            Binary { op, left, right } => eval(self.emit(*left), binary(*op, self.emit(*right))),
            Call { callee, arguments } => {
                let first = self.emit(*callee);
                let operands = arguments.iter().map(|&id| self.operand(id)).collect();
                let args = Arguments {
                    operands,
                    capture_count: 0,
                };
                eval(first, Continuation::Apply(Arc::new(args)))
            },
            If {
                condition,
                consequent,
                alternative,
            } => eval(
                self.emit(*condition),
                Continuation::Branch {
                    yes: self.emit(*consequent),
                    no: self.emit(*alternative),
                },
            ),
        }
    }
}

fn eval(first: CodeId, then: Continuation) -> Action {
    Action::Eval {
        first,
        save: CapturePlan::PENDING,
        then,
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

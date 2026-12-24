use super::storage::{ExprKind, Id};
use super::{Ast, Expr};

/// A depth-first visit, with direct children between entry and exit.
#[derive(Clone, Copy, Debug)]
pub enum Event<'a> {
    Enter(Expr<'a>),
    Exit(Expr<'a>),
}

impl Ast<'_> {
    /// Visit each expression on entry and exit. Siblings are in source order,
    /// including a where expression's body before its definitions.
    pub fn walk(&self) -> impl Iterator<Item = Event<'_>> {
        let mut stack = vec![Event::Enter(self.root())];
        std::iter::from_fn(move || {
            let event = stack.pop()?;
            if let Event::Enter(expr) = event {
                stack.push(Event::Exit(expr));
                let start = stack.len();
                expr.for_each_child(|child| stack.push(Event::Enter(child)));
                stack[start..].reverse();
            }
            Some(event)
        })
    }
}

impl ExprKind {
    pub(super) fn for_each_child(&self, mut visit: impl FnMut(&Id)) {
        match self {
            Self::Identifier
            | Self::Number
            | Self::String(_)
            | Self::Boolean(_)
            | Self::Null
            | Self::SourceRef { .. } => {},
            Self::Group(inner) => visit(inner),
            Self::List(items) => items.iter().for_each(visit),
            Self::Record(fields) => fields.iter().for_each(|field| visit(&field.value)),
            Self::Prefix { operand, .. } => visit(operand),
            Self::Binary { left, right, .. } => {
                visit(left);
                visit(right);
            },
            Self::Call { callee, arguments } => {
                visit(callee);
                arguments.iter().for_each(visit);
            },
            Self::FieldAccess { record, .. } => visit(record),
            Self::Index { collection, index } => {
                visit(collection);
                visit(index);
            },
            Self::Lambda { body, .. } => visit(body),
            Self::If {
                condition,
                consequent,
                alternative,
            } => {
                visit(condition);
                visit(consequent);
                visit(alternative);
            },
            Self::Where { body, definitions } => {
                visit(body);
                definitions
                    .iter()
                    .for_each(|definition| visit(&definition.value));
            },
        }
    }
}

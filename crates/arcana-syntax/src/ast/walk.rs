use super::storage::Part;
use super::{Ast, Expr};

/// A depth-first visit, with direct children between entry and exit.
#[derive(Clone, Copy, Debug)]
pub enum Event<'a> {
    Enter(Expr<'a>),
    Exit(Expr<'a>),
}

impl Ast {
    /// Visit each expression on entry and exit. Siblings are in source order,
    /// including a where expression's body before its definitions.
    pub fn walk(&self) -> impl Iterator<Item = Event<'_>> {
        let mut stack = vec![Event::Enter(self.root())];
        std::iter::from_fn(move || {
            let event = stack.pop()?;
            if let Event::Enter(expr) = event {
                stack.push(Event::Exit(expr));
                let start = stack.len();
                expr.node().kind.for_each_part(|part| {
                    if let Part::Expr(child) = part {
                        stack.push(Event::Enter(Expr::new(self, &child)));
                    }
                });
                stack[start..].reverse();
            }
            Some(event)
        })
    }
}

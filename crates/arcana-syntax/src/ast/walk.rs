use super::storage::{Id, Part};
use super::{Ast, Expr};

/// A depth-first visit, with direct children between entry and exit.
#[derive(Clone, Copy, Debug)]
pub enum Event<'a> {
    Enter(Expr<'a>),
    Exit(Expr<'a>),
}

// Store only the local ID on the stack. All views borrow the same AST.
enum Pending {
    Enter(Id),
    Exit(Id),
}

impl Ast {
    /// Visit each expression on entry and exit. Siblings are in source order,
    /// including a where expression's body before its definitions.
    pub fn walk(&self) -> impl Iterator<Item = Event<'_>> {
        let mut stack = vec![Pending::Enter(self.root)];
        std::iter::from_fn(move || match stack.pop()? {
            Pending::Enter(id) => {
                stack.push(Pending::Exit(id));
                let start = stack.len();
                self.tree[id].kind.for_each_part(|part| {
                    if let Part::Expr(child) = part {
                        stack.push(Pending::Enter(child));
                    }
                });
                stack[start..].reverse();
                Some(Event::Enter(Expr::new(self, &id)))
            },
            Pending::Exit(id) => Some(Event::Exit(Expr::new(self, &id))),
        })
    }
}

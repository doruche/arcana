use std::ops::{Index, IndexMut};

use super::{Ast, Expr};

/// One pass-local value per expression, indexed by views of the same AST.
/// Indexing with a view of another tree panics, even for the same source.
pub struct ExprMap<'a, T> {
    ast: &'a Ast,
    values: Vec<T>,
}

impl Ast {
    /// Allocate a dense table without exposing the tree's storage IDs.
    pub fn expr_map<T: Clone>(&self, initial: T) -> ExprMap<'_, T> {
        ExprMap {
            ast: self,
            values: vec![initial; self.tree.len()],
        }
    }
}

impl<T> Index<Expr<'_>> for ExprMap<'_, T> {
    type Output = T;

    fn index(&self, expr: Expr<'_>) -> &T {
        &self.values[expr.index_in(self.ast)]
    }
}

impl<T> IndexMut<Expr<'_>> for ExprMap<'_, T> {
    fn index_mut(&mut self, expr: Expr<'_>) -> &mut T {
        &mut self.values[expr.index_in(self.ast)]
    }
}

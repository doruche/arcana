//! A syntax tree and read-only views of its nodes.

mod map;
pub mod storage;
mod view;
mod walk;

use std::fmt;

use arcana_source::SourceText;

pub use map::ExprMap;
pub use view::{
    Definition, Definitions, Expr, ExprKind, Expressions, Field, Fields, Identifier, Parameters,
    SourceRef,
};
pub use walk::Event;

/// The syntax of one complete expression, tied to its source unit.
pub struct Ast {
    source: SourceText,
    tree: storage::Tree,
    root: storage::Id,
}

impl fmt::Debug for Ast {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Ast")
            .field("root", &self.root)
            .field("nodes", &self.tree)
            .finish()
    }
}

impl Ast {
    /// Takes ownership of one tree and checks its structure and byte ranges.
    /// The producer is responsible for matching the syntax to the source.
    ///
    /// # Panics
    ///
    /// Panics for invalid UTF-8 ranges, out-of-order parts or nodes that
    /// do not form one tree with children allocated before their parent.
    pub fn from_storage(source: &SourceText, tree: storage::Tree, root: storage::Id) -> Self {
        tree.check(source, root);
        Self {
            source: source.clone(),
            tree,
            root,
        }
    }

    pub fn source(&self) -> &SourceText {
        &self.source
    }

    pub fn root(&self) -> Expr<'_> {
        Expr::new(self, &self.root)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnaryOp {
    Negate,
    Not,
    Arcanum,
    Decipher,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BinaryOp {
    Add,
    Subtract,
    Multiply,
    Divide,
    Remainder,
    Less,
    LessEqual,
    Greater,
    GreaterEqual,
    Equal,
    NotEqual,
    And,
    Or,
}

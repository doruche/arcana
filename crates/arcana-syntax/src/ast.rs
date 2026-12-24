//! A syntax tree and read-only views of its nodes.

pub mod storage;
mod view;
mod walk;

use std::fmt;

use arcana_source::SourceText;

pub use view::{
    Definition, Definitions, Expr, ExprKind, Expressions, Field, Fields, Identifier, Parameters,
    SourceRef,
};
pub use walk::Event;

/// The syntax of one complete expression, tied to its source unit.
pub struct Ast<'src> {
    source: &'src SourceText<'src>,
    tree: storage::Tree,
    root: storage::Id,
}

impl fmt::Debug for Ast<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Ast")
            .field("root", &self.root)
            .field("nodes", &self.tree)
            .finish()
    }
}

impl<'src> Ast<'src> {
    /// Takes ownership of the tree without repeating the producer's checks.
    ///
    /// The producer must supply the original source and uphold the range
    /// and structure requirements of [`storage`]. Invalid ranges can cause
    /// a panic when a view reads the corresponding text.
    pub fn from_storage(
        source: &'src SourceText<'src>,
        tree: storage::Tree,
        root: storage::Id,
    ) -> Self {
        Self { source, tree, root }
    }

    pub fn source(&self) -> &'src SourceText<'src> {
        self.source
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

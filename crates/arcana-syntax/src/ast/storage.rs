//! Low-level syntax tree construction for producers.
//!
//! Every range must select its original spelling in the same source unit.
//! Child ranges lie inside their parent and members follow source order.
//! See [`super::Ast::from_storage`] for the handoff to consumers.

use std::fmt;
use std::ops::Index;
use std::sync::Arc;

use arcana_source::TextRange;

use super::{BinaryOp, UnaryOp};

/// The position of a syntax node in its tree.
#[derive(Clone, Copy, Eq, PartialEq)]
pub struct Id(pub(super) usize);

impl fmt::Debug for Id {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "n{}", self.0)
    }
}

/// Nodes are stored flat so releasing a tree takes constant call-stack space,
/// even when parsing fails partway through a long operator chain.
#[derive(Default)]
pub struct Tree {
    nodes: Vec<Expr>,
}

impl Tree {
    pub(super) fn len(&self) -> usize {
        self.nodes.len()
    }

    /// Every child must already exist in this tree.
    pub fn push(&mut self, expr: Expr) -> Id {
        let id = Id(self.nodes.len());
        self.nodes.push(expr);
        id
    }
}

impl Index<Id> for Tree {
    type Output = Expr;

    fn index(&self, id: Id) -> &Expr {
        &self.nodes[id.0]
    }
}

impl fmt::Debug for Tree {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_map()
            .entries(self.nodes.iter().enumerate().map(|(i, expr)| (Id(i), expr)))
            .finish()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expr {
    pub kind: ExprKind,
    pub range: TextRange,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExprKind {
    Identifier,
    Number,
    /// The decoded sequence of Unicode scalar values.
    String(Arc<str>),
    Boolean(bool),
    Null,
    SourceRef {
        content: TextRange,
    },
    Group(Id),
    List(Vec<Id>),
    Record(Vec<Field>),
    Prefix {
        op: UnaryOp,
        operand: Id,
    },
    Binary {
        op: BinaryOp,
        left: Id,
        right: Id,
    },
    Call {
        callee: Id,
        arguments: Vec<Id>,
    },
    FieldAccess {
        record: Id,
        name: TextRange,
    },
    Index {
        collection: Id,
        index: Id,
    },
    Lambda {
        parameters: Vec<TextRange>,
        body: Id,
    },
    If {
        condition: Id,
        consequent: Id,
        alternative: Id,
    },
    Where {
        body: Id,
        definitions: Vec<Definition>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub name: TextRange,
    pub value: Id,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Definition {
    pub name: TextRange,
    pub value: Id,
}

//! Low-level syntax tree construction for producers.
//!
//! Every range must select its original spelling in the same source unit.
//! Child ranges lie inside their parent and members follow source order.
//! See [`super::Ast::from_storage`] for the handoff to consumers.

use std::sync::Arc;

use arcana_source::TextRange;

use super::{BinaryOp, UnaryOp};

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
    Group(Box<Expr>),
    List(Vec<Expr>),
    Record(Vec<Field>),
    Prefix {
        op: UnaryOp,
        operand: Box<Expr>,
    },
    Binary {
        op: BinaryOp,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    Call {
        callee: Box<Expr>,
        arguments: Vec<Expr>,
    },
    FieldAccess {
        record: Box<Expr>,
        name: TextRange,
    },
    Index {
        collection: Box<Expr>,
        index: Box<Expr>,
    },
    Lambda {
        parameters: Vec<TextRange>,
        body: Box<Expr>,
    },
    If {
        condition: Box<Expr>,
        consequent: Box<Expr>,
        alternative: Box<Expr>,
    },
    Where {
        body: Box<Expr>,
        definitions: Vec<Definition>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Field {
    pub name: TextRange,
    pub value: Expr,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Definition {
    pub name: TextRange,
    pub value: Expr,
}

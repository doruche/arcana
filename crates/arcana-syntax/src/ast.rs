//! Source ranges refer to the original unit, including delimiters.

use arcana_source::TextRange;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expr {
    pub kind: ExprKind,
    pub range: TextRange,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ExprKind {
    Identifier,
    Number,
    String,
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

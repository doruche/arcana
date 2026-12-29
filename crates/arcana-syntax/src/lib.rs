#![doc = include_str!("../README.md")]

pub mod ast;
pub mod identifier;
pub mod token;

pub use token::{Lexeme, Token, TokenKind};

/// A prefix operation shared by the AST and Bound IR.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnaryOp {
    Negate,
    Not,
    Arcanum,
    Decipher,
}

/// An infix operation after parsing has established operand grouping.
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

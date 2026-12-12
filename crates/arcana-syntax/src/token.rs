//! Token kinds and their locations in a source unit.

use arcana_source::TextRange;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TokenKind {
    Identifier,
    NumberLiteral,
    StringLiteral,
    Where,
    If,
    Then,
    Else,
    Arcanum,
    Decipher,
    Not,
    And,
    Or,
    True,
    False,
    Null,
    Plus,
    Minus,
    Star,
    Slash,
    Percent,
    Lt,
    LtEq,
    Gt,
    GtEq,
    Eq,
    EqEq,
    BangEq,
    LParen,
    RParen,
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Comma,
    Colon,
    Dot,
    SourceRef,
    Pipe,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Token {
    pub kind: TokenKind,
    pub range: TextRange,
}

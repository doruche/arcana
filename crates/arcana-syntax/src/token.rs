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

/// A complete token with its original spelling.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Token<'src> {
    kind: TokenKind,
    start: usize,
    text: &'src str,
}

impl<'src> Token<'src> {
    pub fn kind(self) -> TokenKind {
        self.kind
    }

    pub fn range(self) -> TextRange {
        self.start..self.start + self.text.len()
    }

    pub fn text(self) -> &'src str {
        self.text
    }
}

/// One complete piece of source, including trivia between tokens.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Lexeme<'src> {
    Token(Token<'src>),
    /// A nonempty run of spaces, tabs and line breaks.
    Whitespace {
        start: usize,
        text: &'src str,
    },
    /// Includes the opening `//`, excludes the line break.
    LineComment {
        start: usize,
        text: &'src str,
    },
}

impl<'src> Lexeme<'src> {
    pub fn range(self) -> TextRange {
        match self {
            Self::Token(token) => token.range(),
            Self::Whitespace { start, text } | Self::LineComment { start, text } => {
                start..start + text.len()
            },
        }
    }

    pub fn text(self) -> &'src str {
        match self {
            Self::Token(token) => token.text(),
            Self::Whitespace { text, .. } | Self::LineComment { text, .. } => text,
        }
    }
}

/// Low-level tokens for scanning and parser lookahead.
pub mod storage {
    use arcana_source::{SourceText, TextRange};

    use super::TokenKind;

    #[derive(Clone, Debug, Eq, PartialEq)]
    pub struct Token {
        pub kind: TokenKind,
        pub range: TextRange,
    }

    impl Token {
        /// The producer must supply the source that yielded this token.
        ///
        /// # Panics
        ///
        /// Panics if the range does not select a valid source slice.
        pub fn view<'src>(&self, source: &'src SourceText) -> super::Token<'src> {
            super::Token {
                kind: self.kind,
                start: self.range.start,
                text: source.slice(self.range.clone()).expect("valid token range"),
            }
        }
    }
}

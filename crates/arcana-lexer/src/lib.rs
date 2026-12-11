//! Tokenization of a single Arcana source unit.

use arcana_source::{SourceText, TextRange};
use arcana_syntax::{Token, TokenKind};
use unicode_ident::{is_xid_continue, is_xid_start};

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LexError {
    UnsupportedCharacter { character: char, range: TextRange },
    UnterminatedString { range: TextRange },
    UnsupportedEscape { range: TextRange },
}

/// Scans tokens in source order, skipping whitespace.
/// Each token or error consumes input and carries its original byte range.
pub struct Lexer<'src> {
    text: &'src str,
    offset: usize,
}

impl<'src> Lexer<'src> {
    pub fn new(source: &SourceText<'src>) -> Self {
        Self {
            text: source.as_str(),
            offset: source.content_start(),
        }
    }

    fn word(&mut self, start: usize) -> TokenKind {
        for ch in self.text[self.offset..]
            .chars()
            .take_while(|&ch| is_xid_continue(ch))
        {
            self.offset += ch.len_utf8();
        }
        match &self.text[start..self.offset] {
            "where" => TokenKind::Where,
            "if" => TokenKind::If,
            "then" => TokenKind::Then,
            "else" => TokenKind::Else,
            "arcanum" => TokenKind::Arcanum,
            "decipher" => TokenKind::Decipher,
            "not" => TokenKind::Not,
            "and" => TokenKind::And,
            "or" => TokenKind::Or,
            "true" => TokenKind::True,
            "false" => TokenKind::False,
            "null" => TokenKind::Null,
            _ => TokenKind::Identifier,
        }
    }

    fn number(&mut self) -> TokenKind {
        self.offset += self.text[self.offset..]
            .bytes()
            .take_while(u8::is_ascii_digit)
            .count();
        TokenKind::NumberLiteral
    }

    fn string(&mut self, start: usize) -> Result<TokenKind, LexError> {
        let mut chars = self.text[self.offset..].chars().peekable();
        let mut first_escape = None;
        while let Some(ch) = chars.next() {
            match ch {
                '\r' | '\n' => break,
                '"' => {
                    self.offset += 1;
                    return match first_escape {
                        Some(range) => Err(LexError::UnsupportedEscape { range }),
                        None => Ok(TokenKind::StringLiteral),
                    };
                },
                '\\' => {
                    let escape_start = self.offset;
                    self.offset += 1;
                    // Consume the pair together so an escaped quote does not
                    // end recovery early and expose the rest as tokens.
                    if let Some(next) = chars.next_if(|c| !matches!(c, '\r' | '\n')) {
                        self.offset += next.len_utf8();
                    }
                    first_escape.get_or_insert(escape_start..self.offset);
                },
                _ => self.offset += ch.len_utf8(),
            }
        }
        Err(LexError::UnterminatedString {
            range: start..self.offset,
        })
    }

    fn take_equal(&mut self) -> bool {
        if self.text[self.offset..].starts_with('=') {
            self.offset += 1;
            return true;
        }
        false
    }
}

impl Iterator for Lexer<'_> {
    type Item = Result<Token, LexError>;

    fn next(&mut self) -> Option<Self::Item> {
        let (start, ch) = loop {
            let start = self.offset;
            let ch = self.text[start..].chars().next()?;
            self.offset += ch.len_utf8();
            if !matches!(ch, ' ' | '\t' | '\r' | '\n') {
                break (start, ch);
            }
        };

        let kind = match ch {
            '(' => TokenKind::LParen,
            ')' => TokenKind::RParen,
            '{' => TokenKind::LBrace,
            '}' => TokenKind::RBrace,
            '[' => TokenKind::LBracket,
            ']' => TokenKind::RBracket,
            ',' => TokenKind::Comma,
            ':' => TokenKind::Colon,
            '|' => TokenKind::Pipe,
            '+' => TokenKind::Plus,
            '-' => TokenKind::Minus,
            '*' => TokenKind::Star,
            '/' => TokenKind::Slash,
            '%' => TokenKind::Percent,
            '=' if self.take_equal() => TokenKind::EqEq,
            '=' => TokenKind::Eq,
            '!' if self.take_equal() => TokenKind::BangEq,
            '<' if self.take_equal() => TokenKind::LtEq,
            '<' => TokenKind::Lt,
            '>' if self.take_equal() => TokenKind::GtEq,
            '>' => TokenKind::Gt,
            '0'..='9' => self.number(),
            '"' => match self.string(start) {
                Ok(kind) => kind,
                Err(error) => return Some(Err(error)),
            },
            '_' => self.word(start),
            ch if is_xid_start(ch) => self.word(start),
            character => {
                return Some(Err(LexError::UnsupportedCharacter {
                    character,
                    range: start..self.offset,
                }));
            },
        };
        Some(Ok(Token {
            kind,
            range: start..self.offset,
        }))
    }
}

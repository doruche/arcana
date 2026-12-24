mod string;

use std::sync::Arc;

use arcana_source::SourceText;
use arcana_syntax::TokenKind;
use arcana_syntax::token::storage::Token;
use unicode_ident::{is_xid_continue, is_xid_start};

use crate::error::LexError;

#[cfg(test)]
mod tests;

/// A leading '<' stays pending until the parser knows its role.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum Scan {
    /// Only a string literal carries a decoded value.
    Token(Token, Option<Arc<str>>),
    LessThan {
        start: usize,
    },
    Eof(usize),
}

pub(crate) struct Lexer<'src> {
    text: &'src str,
    offset: usize,
}

impl<'src> Lexer<'src> {
    pub(crate) fn new(source: &SourceText<'src>) -> Self {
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

    fn skip_trivia(&mut self) {
        loop {
            let rest = self.text[self.offset..].trim_start_matches([' ', '\t', '\r', '\n']);
            self.offset = self.text.len() - rest.len();
            if !rest.starts_with("//") {
                return;
            }
            self.offset += rest.find(['\r', '\n']).unwrap_or(rest.len());
        }
    }

    fn take_equal(&mut self) -> bool {
        if self.text[self.offset..].starts_with('=') {
            self.offset += 1;
            return true;
        }
        false
    }

    pub(crate) fn finish_comparison(&mut self, start: usize) -> Token {
        let kind = if self.take_equal() {
            TokenKind::LtEq
        } else {
            TokenKind::Lt
        };
        Token {
            kind,
            range: start..self.offset,
        }
    }

    pub(crate) fn finish_source_ref(&mut self, start: usize) -> Result<Token, LexError> {
        let Some(end) = self.text[self.offset..].find('>') else {
            return Err(LexError::UnterminatedSourceRef {
                range: start..self.text.len(),
            });
        };
        self.offset += end + 1;
        Ok(Token {
            kind: TokenKind::SourceRef,
            range: start..self.offset,
        })
    }

    pub(crate) fn scan(&mut self) -> Result<Scan, LexError> {
        self.skip_trivia();
        let start = self.offset;
        let Some(ch) = self.text[start..].chars().next() else {
            return Ok(Scan::Eof(start));
        };
        self.offset += ch.len_utf8();

        let mut string = None;
        let kind = match ch {
            '(' => TokenKind::LParen,
            ')' => TokenKind::RParen,
            '{' => TokenKind::LBrace,
            '}' => TokenKind::RBrace,
            '[' => TokenKind::LBracket,
            ']' => TokenKind::RBracket,
            ',' => TokenKind::Comma,
            ':' => TokenKind::Colon,
            '.' => TokenKind::Dot,
            '|' => TokenKind::Pipe,
            '+' => TokenKind::Plus,
            '-' => TokenKind::Minus,
            '*' => TokenKind::Star,
            '/' => TokenKind::Slash,
            '%' => TokenKind::Percent,
            '=' if self.take_equal() => TokenKind::EqEq,
            '=' => TokenKind::Eq,
            '!' if self.take_equal() => TokenKind::BangEq,
            '<' => return Ok(Scan::LessThan { start }),
            '>' if self.take_equal() => TokenKind::GtEq,
            '>' => TokenKind::Gt,
            '0'..='9' => self.number(),
            '"' => {
                let mut value = String::new();
                self.offset = string::scan(self.text, start, |ch| value.push(ch))?;
                string = Some(Arc::from(value));
                TokenKind::StringLiteral
            },
            '_' => self.word(start),
            ch if is_xid_start(ch) => self.word(start),
            character => {
                return Err(LexError::UnsupportedCharacter {
                    character,
                    range: start..self.offset,
                });
            },
        };
        Ok(Scan::Token(
            Token {
                kind,
                range: start..self.offset,
            },
            string,
        ))
    }
}

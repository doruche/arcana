use arcana_source::SourceText;
use arcana_syntax::{Token, TokenKind};
use unicode_ident::{is_xid_continue, is_xid_start};

use crate::error::LexError;

#[cfg(test)]
mod tests;

/// A leading '<' stays pending until the parser knows its role.
#[derive(Debug, Eq, PartialEq)]
pub(crate) enum Scan {
    Token(Token),
    LessThan { start: usize },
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
                    // Skip escaped quotes while looking for the closing quote.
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
        let (start, ch) = loop {
            let start = self.offset;
            let Some(ch) = self.text[start..].chars().next() else {
                return Ok(Scan::Eof(start));
            };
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
            '"' => self.string(start)?,
            '_' => self.word(start),
            ch if is_xid_start(ch) => self.word(start),
            character => {
                return Err(LexError::UnsupportedCharacter {
                    character,
                    range: start..self.offset,
                });
            },
        };
        Ok(Scan::Token(Token {
            kind,
            range: start..self.offset,
        }))
    }
}

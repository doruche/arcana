//! Scanning for the identifier and `where` forms of Arcana.

use arcana_source::{SourceText, TextRange};
use arcana_syntax::{Token, TokenKind};
use unicode_ident::{is_xid_continue, is_xid_start};

/// The lexer encountered a character outside the supported token forms.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UnsupportedCharacter {
    pub character: char,
    pub range: TextRange,
}

/// Scans one source unit. After an error, iteration resumes after the
/// unsupported character. Every range indexes the original source text.
pub fn lex(source: SourceText<'_>) -> impl Iterator<Item = Result<Token, UnsupportedCharacter>> {
    let text = source.as_str();
    let mut offset = source.content_start();

    std::iter::from_fn(move || {
        loop {
            let start = offset;
            let mut chars = text[start..].chars();
            let first = chars.next()?;
            offset += first.len_utf8();

            if matches!(first, ' ' | '\t' | '\r' | '\n') {
                continue;
            }

            if first != '_' && !is_xid_start(first) {
                return Some(Err(UnsupportedCharacter {
                    character: first,
                    range: start..offset,
                }));
            }

            for ch in chars.take_while(|&ch| is_xid_continue(ch)) {
                offset += ch.len_utf8();
            }

            let range = start..offset;
            let kind = match &text[range.clone()] {
                "where" => TokenKind::Where,
                _ => TokenKind::Identifier,
            };
            return Some(Ok(Token { kind, range }));
        }
    })
}

//! Spelling and comparison rules shared by the lexer, bindings and dependency names.

use std::borrow::Cow;

use unicode_ident::is_xid_start;
use unicode_normalization::UnicodeNormalization;

use crate::TokenKind;

/// Whether a character can begin an identifier or keyword.
pub fn is_start(ch: char) -> bool {
    ch == '_' || is_xid_start(ch)
}

pub use unicode_ident::is_xid_continue as is_continue;

/// Whether a whole spelling forms a single identifier, excluding keywords.
pub fn is_identifier(text: &str) -> bool {
    let mut chars = text.chars();
    chars.next().is_some_and(is_start)
        && chars.all(is_continue)
        && word_kind(text) == TokenKind::Identifier
}

/// Classify a complete word after its character boundaries have been checked.
pub fn word_kind(text: &str) -> TokenKind {
    match text {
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

/// Produces the NFC key for binding, field and dependency name comparisons.
/// This does not check whether the input is a valid identifier.
pub fn normalize(text: &str) -> Cow<'_, str> {
    if text.is_ascii() {
        Cow::Borrowed(text)
    } else {
        Cow::Owned(text.nfc().collect())
    }
}

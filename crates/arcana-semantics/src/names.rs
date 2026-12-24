use std::borrow::Cow;

use arcana_diagnostics::Diagnostic;
use arcana_ir::Name;
use arcana_source::{SourceText, TextRange};
use arcana_syntax::ast::Identifier;
use unicode_normalization::UnicodeNormalization;

pub(super) fn normalize(text: &str) -> Cow<'_, str> {
    if text.is_ascii() {
        Cow::Borrowed(text)
    } else {
        Cow::Owned(text.nfc().collect())
    }
}

pub(super) fn name(identifier: Identifier<'_>) -> Name {
    Name {
        normalized: normalize(identifier.text()).into(),
        range: identifier.range(),
    }
}

pub(super) fn duplicate(
    source: &SourceText<'_>,
    role: &str,
    repeated: Identifier<'_>,
    first: &TextRange,
) -> Diagnostic {
    let original = source.slice(first.clone()).expect("valid identifier range");
    Diagnostic::error(
        format!("duplicate {role} '{}'", repeated.text()),
        repeated.range(),
    )
    .with_note(format!("first {role} '{original}' is here"), first.clone())
}

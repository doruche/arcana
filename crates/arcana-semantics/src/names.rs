use std::borrow::Cow;

use arcana_diagnostics::Diagnostic;
use arcana_ir::Name;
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

pub(super) fn duplicate(role: &str, repeated: Identifier<'_>, first: Identifier<'_>) -> Diagnostic {
    Diagnostic::error(
        format!("duplicate {role} '{}'", repeated.text()),
        repeated.range(),
    )
    .with_note(
        format!("first {role} '{}' is here", first.text()),
        first.range(),
    )
}

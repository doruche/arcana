use arcana_source::TextRange;

/// An error describing a primary byte range in a single input.
#[derive(Debug, Eq, PartialEq)]
pub struct Diagnostic {
    pub message: String,
    pub range: TextRange,
}

impl Diagnostic {
    pub fn error(message: impl Into<String>, range: TextRange) -> Self {
        Self {
            message: message.into(),
            range,
        }
    }
}

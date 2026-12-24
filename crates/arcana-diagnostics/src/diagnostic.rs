use arcana_source::TextRange;

/// An error describing a primary byte range in a single input.
#[derive(Debug, Eq, PartialEq)]
pub struct Diagnostic {
    pub message: String,
    pub range: TextRange,
    pub notes: Vec<Note>,
}

/// A related location in the same source unit as the primary error.
#[derive(Debug, Eq, PartialEq)]
pub struct Note {
    pub message: String,
    pub range: TextRange,
}

impl Diagnostic {
    pub fn error(message: impl Into<String>, range: TextRange) -> Self {
        Self {
            message: message.into(),
            range,
            notes: Vec::new(),
        }
    }

    #[must_use]
    pub fn with_note(mut self, message: impl Into<String>, range: TextRange) -> Self {
        self.notes.push(Note {
            message: message.into(),
            range,
        });
        self
    }
}

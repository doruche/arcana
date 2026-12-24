use arcana_source::TextRange;

/// An error describing a primary byte range in a single input.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Diagnostic {
    pub message: String,
    pub range: TextRange,
    pub notes: Vec<Note>,
}

/// One related location. Notes attached to a diagnostic share its source unit.
/// Standalone notes can be displayed with a different input.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Note {
    pub message: String,
    pub range: TextRange,
}

impl Diagnostic {
    /// Covers the invalid sequence or the remaining bytes of an incomplete one.
    pub fn invalid_utf8(error: &std::string::FromUtf8Error) -> Self {
        let utf8 = error.utf8_error();
        let start = utf8.valid_up_to();
        let end = utf8
            .error_len()
            .map_or(error.as_bytes().len(), |len| start + len);
        Self::error("invalid UTF-8 input", start..end)
    }

    /// Creates a diagnostic at a byte range in a single input.
    pub fn error(message: impl Into<String>, range: TextRange) -> Self {
        Self {
            message: message.into(),
            range,
            notes: Vec::new(),
        }
    }

    /// Adds a related location in the same input.
    /// Each note follows the primary error on its own line.
    ///
    /// ```rust
    /// use arcana_diagnostics::Diagnostic;
    /// use arcana_source::SourceText;
    ///
    /// let source = SourceText::new("|x,\r\nx| x");
    /// let error = Diagnostic::error("duplicate parameter 'x'", 5..6)
    ///     .with_note("first parameter 'x' here", 1..2);
    /// assert_eq!(
    ///     error.display("main.arc", Some(&source)).to_string(),
    ///     "main.arc:2:1: error: duplicate parameter 'x'\nmain.arc:1:2: note: first parameter 'x' here"
    /// );
    /// ```
    #[must_use]
    pub fn with_note(mut self, message: impl Into<String>, range: TextRange) -> Self {
        self.notes.push(Note {
            message: message.into(),
            range,
        });
        self
    }
}

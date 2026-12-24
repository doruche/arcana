use std::fmt;

use arcana_source::{SourceText, TextRange};

use crate::Diagnostic;

/// A diagnostic paired with its input, with one line per location.
pub struct DiagnosticDisplay<'a> {
    diagnostic: &'a Diagnostic,
    name: &'a str,
    source: Option<&'a SourceText<'a>>,
}

impl Diagnostic {
    /// Formats the location as a line and column when the start offset maps
    /// to a source position. Otherwise the location is the original byte range.
    pub fn display<'a>(
        &'a self,
        name: &'a str,
        source: Option<&'a SourceText<'a>>,
    ) -> DiagnosticDisplay<'a> {
        DiagnosticDisplay {
            diagnostic: self,
            name,
            source,
        }
    }
}

impl DiagnosticDisplay<'_> {
    fn location(&self, f: &mut fmt::Formatter<'_>, range: &TextRange) -> fmt::Result {
        write!(f, "{}:", self.name)?;
        if let Some(position) = self.source.and_then(|source| source.position(range.start)) {
            write!(f, "{}:{}", position.line, position.column)
        } else {
            write!(f, "{range:?}")
        }
    }
}

impl fmt::Display for DiagnosticDisplay<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.location(f, &self.diagnostic.range)?;
        write!(f, ": error: {}", self.diagnostic.message)?;
        for note in &self.diagnostic.notes {
            writeln!(f)?;
            self.location(f, &note.range)?;
            write!(f, ": note: {}", note.message)?;
        }
        Ok(())
    }
}

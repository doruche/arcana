use std::fmt;

use arcana_source::{SourceText, TextRange};

use crate::{Diagnostic, Note};

/// A diagnostic paired with its input, with one line per location.
pub struct DiagnosticDisplay<'a> {
    diagnostic: &'a Diagnostic,
    name: &'a str,
    source: Option<&'a SourceText>,
}

impl Diagnostic {
    /// Formats the location as a line and column when the start offset maps
    /// to a source position. Otherwise the location is the original byte range.
    pub fn display<'a>(
        &'a self,
        name: &'a str,
        source: Option<&'a SourceText>,
    ) -> DiagnosticDisplay<'a> {
        DiagnosticDisplay {
            diagnostic: self,
            name,
            source,
        }
    }
}

impl Note {
    /// Formats one related location with its own input context.
    pub fn display<'a>(
        &'a self,
        name: &'a str,
        source: Option<&'a SourceText>,
    ) -> impl fmt::Display + 'a {
        fmt::from_fn(move |f| {
            location(f, name, source, &self.range)?;
            write!(f, ": note: {}", self.message)
        })
    }
}

fn location(
    f: &mut fmt::Formatter<'_>,
    name: &str,
    source: Option<&SourceText>,
    range: &TextRange,
) -> fmt::Result {
    write!(f, "{name}:")?;
    if let Some(position) = source.and_then(|source| source.position(range.start)) {
        write!(f, "{}:{}", position.line, position.column)
    } else {
        write!(f, "{range:?}")
    }
}

impl fmt::Display for DiagnosticDisplay<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        location(f, self.name, self.source, &self.diagnostic.range)?;
        write!(f, ": error: {}", self.diagnostic.message)?;
        for note in &self.diagnostic.notes {
            write!(f, "\n{}", note.display(self.name, self.source))?;
        }
        Ok(())
    }
}

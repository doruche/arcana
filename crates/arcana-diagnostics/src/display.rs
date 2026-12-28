use std::borrow::Cow;
use std::fmt;
use std::path::Path;

use arcana_source::{SourceText, TextRange};

use crate::{Diagnostic, Note};

/// Escape control characters and line separators in a diagnostic label.
/// The original message remains available on the diagnostic or note.
///
/// ```rust
/// use arcana_diagnostics::single_line;
///
/// assert_eq!(single_line("invalid 'x'\n猫\t\x1b"), r"invalid 'x'\n猫\t\u{1b}");
/// ```
pub fn single_line(text: &str) -> Cow<'_, str> {
    let escape = |ch: char| ch.is_control() || matches!(ch, '\u{2028}' | '\u{2029}');
    if !text.contains(escape) {
        return Cow::Borrowed(text);
    }
    let mut line = String::with_capacity(text.len());
    for ch in text.chars() {
        if escape(ch) {
            line.extend(ch.escape_debug());
        } else {
            line.push(ch);
        }
    }
    Cow::Owned(line)
}

/// Format a path as one diagnostic label. Keep the original path for I/O.
pub fn display_path(path: &Path) -> impl fmt::Display + '_ {
    fmt::from_fn(move |f| f.write_str(&single_line(&path.to_string_lossy())))
}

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
    ///
    /// ```rust
    /// use arcana_diagnostics::Note;
    /// use arcana_source::SourceText;
    ///
    /// let source = SourceText::new("  <target>");
    /// let note = Note { message: "referenced here".into(), range: 2..10 };
    /// assert_eq!(
    ///     note.display("entry.arc", Some(&source)).to_string(),
    ///     "entry.arc:1:3: note: referenced here"
    /// );
    /// ```
    pub fn display<'a>(
        &'a self,
        name: &'a str,
        source: Option<&'a SourceText>,
    ) -> impl fmt::Display + 'a {
        fmt::from_fn(move |f| {
            location(f, name, source, &self.range)?;
            write!(f, ": note: {}", single_line(&self.message))
        })
    }
}

fn location(
    f: &mut fmt::Formatter<'_>,
    name: &str,
    source: Option<&SourceText>,
    range: &TextRange,
) -> fmt::Result {
    write!(f, "{}:", single_line(name))?;
    if let Some(position) = source.and_then(|source| source.position(range.start)) {
        write!(f, "{}:{}", position.line, position.column)
    } else {
        write!(f, "{range:?}")
    }
}

impl fmt::Display for DiagnosticDisplay<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        location(f, self.name, self.source, &self.diagnostic.range)?;
        write!(f, ": error: {}", single_line(&self.diagnostic.message))?;
        for note in &self.diagnostic.notes {
            write!(f, "\n{}", note.display(self.name, self.source))?;
        }
        Ok(())
    }
}

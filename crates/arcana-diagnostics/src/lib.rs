//! Source diagnostics shared by Arcana's tools.

use arcana_source::TextRange;

/// An error describing a primary byte range in a single input.
#[derive(Debug, Eq, PartialEq)]
pub struct Diagnostic {
    pub message: String,
    pub range: TextRange,
}

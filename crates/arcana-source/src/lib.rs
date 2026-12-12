//! UTF-8 input and byte coordinates within a single source unit.

mod line_index;
mod text;

use std::ops::Range;

pub use text::SourceText;

/// A half-open byte range in the original source, including any leading BOM.
pub type TextRange = Range<usize>;

/// One-based line and Unicode scalar column.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

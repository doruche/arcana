//! UTF-8 input and byte coordinates within a single source unit.

use std::ops::Range;
use std::str::Utf8Error;

/// A half-open byte range in the original source, including any leading BOM.
pub type TextRange = Range<usize>;

/// A borrowed source unit in its original encoding.
#[derive(Clone, Copy, Debug)]
pub struct SourceText<'a>(&'a str);

impl<'a> SourceText<'a> {
    pub fn new(text: &'a str) -> Self {
        Self(text)
    }

    /// Validates the complete input. On failure, `Utf8Error::valid_up_to`
    /// gives the byte offset where the first invalid sequence starts.
    pub fn from_bytes(bytes: &'a [u8]) -> Result<Self, Utf8Error> {
        std::str::from_utf8(bytes).map(Self)
    }

    /// The original text, suitable for indexing with token ranges.
    pub fn as_str(self) -> &'a str {
        self.0
    }

    /// Byte offset of the first character after the optional UTF-8 signature.
    pub fn content_start(self) -> usize {
        if self.0.starts_with('\u{feff}') {
            '\u{feff}'.len_utf8()
        } else {
            0
        }
    }
}

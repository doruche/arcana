//! UTF-8 input and byte coordinates within a single source unit.

use std::ops::Range;
use std::str::Utf8Error;
use std::sync::OnceLock;

/// A half-open byte range in the original source, including any leading BOM.
pub type TextRange = Range<usize>;

/// A borrowed source unit in its original encoding.
#[derive(Debug)]
pub struct SourceText<'a> {
    text: &'a str,
    line_starts: OnceLock<Vec<usize>>,
}

impl<'a> SourceText<'a> {
    pub fn new(text: &'a str) -> Self {
        Self {
            text,
            line_starts: OnceLock::new(),
        }
    }

    /// Validates the complete input. On failure, `Utf8Error::valid_up_to`
    /// gives the byte offset where the first invalid sequence starts.
    pub fn from_bytes(bytes: &'a [u8]) -> Result<Self, Utf8Error> {
        std::str::from_utf8(bytes).map(Self::new)
    }

    /// The complete original text.
    pub fn as_str(&self) -> &'a str {
        self.text
    }

    /// Borrows the original text in a half-open byte range.
    /// Returns `None` for reversed ranges, out-of-bounds offsets, or offsets
    /// inside a UTF-8 character.
    ///
    /// ```
    /// use arcana_source::SourceText;
    ///
    /// let source = SourceText::new("\u{feff}城市");
    /// assert_eq!(source.slice(3..9), Some("城市"));
    /// assert_eq!(source.slice(4..9), None);
    /// assert_eq!(source.slice(9..9), Some(""));
    /// ```
    pub fn slice(&self, range: TextRange) -> Option<&'a str> {
        self.text.get(range)
    }

    /// Maps a character boundary or EOF to a position. Returns `None` for
    /// offsets outside the source or inside a UTF-8 character.
    pub fn line_column(&self, offset: usize) -> Option<LineColumn> {
        if !self.text.is_char_boundary(offset) {
            return None;
        }
        let starts = self.line_starts.get_or_init(|| self.collect_line_starts());
        // The beginning of the signature and the first visible character
        // both denote the beginning of the first line.
        let offset = offset.max(starts[0]);
        let line = starts.partition_point(|&start| start <= offset);
        let prefix = &self.text[starts[line - 1]..offset];
        // Between CR and LF the position still denotes the end of the line.
        let prefix = prefix.strip_suffix('\r').unwrap_or(prefix);
        Some(LineColumn {
            line,
            column: prefix.chars().count() + 1,
        })
    }

    fn collect_line_starts(&self) -> Vec<usize> {
        let mut starts = vec![self.content_start()];
        for (offset, newline) in self.text.match_indices(['\r', '\n']) {
            if newline == "\r" && self.text.as_bytes().get(offset + 1) == Some(&b'\n') {
                continue;
            }
            starts.push(offset + 1);
        }
        starts
    }

    /// Byte offset of the first character after the optional UTF-8 signature.
    pub fn content_start(&self) -> usize {
        if self.text.starts_with('\u{feff}') {
            '\u{feff}'.len_utf8()
        } else {
            0
        }
    }
}

/// One-based line and Unicode scalar column.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct LineColumn {
    pub line: usize,
    pub column: usize,
}

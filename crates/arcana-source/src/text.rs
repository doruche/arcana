use std::string::FromUtf8Error;
use std::sync::{Arc, OnceLock};

use crate::line_index::LineIndex;
use crate::{Position, TextRange};

/// Clones share the original UTF-8 buffer and its lazily built line index.
#[derive(Clone, Debug)]
pub struct SourceText {
    inner: Arc<Source>,
}

#[derive(Debug)]
struct Source {
    text: String,
    line_index: OnceLock<LineIndex>,
}

impl SourceText {
    /// Moves a string into shared storage or copies a borrowed slice once.
    pub fn new(text: impl Into<String>) -> Self {
        Self {
            inner: Arc::new(Source {
                text: text.into(),
                line_index: OnceLock::new(),
            }),
        }
    }

    /// Validates the complete input and reuses the byte buffer on success.
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, FromUtf8Error> {
        String::from_utf8(bytes).map(Self::new)
    }

    /// The complete original text.
    pub fn as_str(&self) -> &str {
        &self.inner.text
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
    pub fn slice(&self, range: TextRange) -> Option<&str> {
        self.as_str().get(range)
    }

    /// Maps a character boundary or EOF to a position. Returns `None` for
    /// offsets outside the source or inside a UTF-8 character.
    pub fn position(&self, offset: usize) -> Option<Position> {
        let text = self.as_str();
        if !text.is_char_boundary(offset) {
            return None;
        }
        Some(self.lines().position(text, offset))
    }

    /// The byte range of a one-based source line, excluding its terminator and
    /// the optional initial signature. A final newline starts an empty line.
    /// Returns `None` for line zero and for lines beyond the end of the input.
    pub fn line_range(&self, line: usize) -> Option<TextRange> {
        self.lines().range(self.as_str(), line)
    }

    fn lines(&self) -> &LineIndex {
        self.inner
            .line_index
            .get_or_init(|| LineIndex::new(self.as_str(), self.content_start()))
    }

    /// Byte offset of the first character after the optional UTF-8 signature.
    pub fn content_start(&self) -> usize {
        if self.as_str().starts_with('\u{feff}') {
            '\u{feff}'.len_utf8()
        } else {
            0
        }
    }
}

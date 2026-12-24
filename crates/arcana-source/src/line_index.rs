use crate::{Position, TextRange};

// Limit the prefix counted per diagnostic on long lines.
const STRIDE: usize = 1024;

#[derive(Debug)]
struct Checkpoint {
    offset: usize,
    column: usize,
}

#[derive(Debug)]
pub(super) struct LineIndex {
    starts: Vec<usize>,
    checkpoints: Vec<Checkpoint>,
}

impl LineIndex {
    pub(super) fn new(text: &str, content_start: usize) -> Self {
        let mut starts = vec![content_start];
        for (offset, newline) in text.match_indices(['\r', '\n']) {
            if newline == "\r" && text.as_bytes().get(offset + 1) == Some(&b'\n') {
                continue;
            }
            starts.push(offset + 1);
        }
        let mut checkpoints = Vec::new();
        for (index, &start) in starts.iter().enumerate() {
            let end = starts
                .get(index + 1)
                .copied()
                .map_or(text.len(), |next| next - 1);
            let mut offset = start;
            let mut column = 1;
            while end - offset > STRIDE {
                let next = text.floor_char_boundary(offset + STRIDE);
                column += text[offset..next].chars().count();
                offset = next;
                checkpoints.push(Checkpoint { offset, column });
            }
        }
        Self {
            starts,
            checkpoints,
        }
    }

    pub(super) fn range(&self, text: &str, line: usize) -> Option<TextRange> {
        let start = *self.starts.get(line.checked_sub(1)?)?;
        let end = match self.starts.get(line) {
            Some(&next) if text[start..next].ends_with("\r\n") => next - 2,
            Some(&next) => next - 1,
            None => text.len(),
        };
        Some(start..end)
    }

    /// The caller validates the byte offset against the indexed text.
    pub(super) fn position(&self, text: &str, offset: usize) -> Position {
        // The signature and the first visible character share column one.
        let offset = offset.max(self.starts[0]);
        let line = self.starts.partition_point(|&start| start <= offset);
        let start = self.starts[line - 1];
        let (from, column) = if offset - start > STRIDE {
            // This line must have at least one checkpoint before the offset.
            let i = self
                .checkpoints
                .partition_point(|point| point.offset <= offset);
            let point = &self.checkpoints[i - 1];
            (point.offset, point.column)
        } else {
            (start, 1)
        };
        let prefix = &text[from..offset];
        // Between CR and LF the position still denotes the end of the line.
        let prefix = prefix.strip_suffix('\r').unwrap_or(prefix);
        Position {
            line,
            column: column + prefix.chars().count(),
        }
    }
}

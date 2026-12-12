use crate::Position;

#[derive(Debug)]
pub(super) struct LineIndex {
    starts: Vec<usize>,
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
        Self { starts }
    }

    /// The caller validates the byte offset against the indexed text.
    pub(super) fn position(&self, text: &str, offset: usize) -> Position {
        // The signature and the first visible character share column one.
        let offset = offset.max(self.starts[0]);
        let line = self.starts.partition_point(|&start| start <= offset);
        let prefix = &text[self.starts[line - 1]..offset];
        // Between CR and LF the position still denotes the end of the line.
        let prefix = prefix.strip_suffix('\r').unwrap_or(prefix);
        Position {
            line,
            column: prefix.chars().count() + 1,
        }
    }
}

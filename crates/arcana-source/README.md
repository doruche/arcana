# arcana-source

`SourceText` holds the UTF-8 input for one source unit and maps byte
offsets to line and column positions.

`SourceText::from_bytes` validates a `Vec<u8>` and reuses its buffer.
On failure, `error.utf8_error().valid_up_to()` gives the offset of the first
invalid sequence in `error.as_bytes()`.
`SourceText::new` takes ownership of a `String` or copies a borrowed `&str`.
Clones share the immutable input and a single lazy line index.

`SourceText::content_start` points past an optional leading UTF-8 signature.
`TextRange` is a half-open byte range within a single source unit.
Use `source.slice(range)` to borrow the corresponding text.
It returns `None` if the range is reversed, extends outside the source, or
splits a UTF-8 character.

## Line and column lookup

Call `source.position(offset)` with a byte offset at a UTF-8 character boundary,
including EOF, to obtain a `Position` with a line and column.
The first valid query builds a line index that the source reuses.
The index stores occasional column counts on long lines so reporting many
errors on the same line only requires counting short UTF-8 slices.
An out-of-bounds offset or an offset inside a character returns `None`.

Lines and columns start at one.
Each Unicode scalar value counts as one column, including tabs and combining
marks.
A leading UTF-8 signature occupies zero columns.
LF, CRLF, and CR each advance one line.
Both bytes of CRLF denote the end of the preceding line.

`source.line_range(line)` returns the original byte range of one line.
It excludes the initial signature and the line terminator.
The empty input has one empty line, and a final line terminator adds
an empty line at EOF.

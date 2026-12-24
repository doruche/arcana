# arcana-source

`SourceText::from_bytes` validates UTF-8 input.
On failure, `Utf8Error::valid_up_to` gives the offset of the first invalid
sequence in the original bytes.
For text already held as a Rust string, use `SourceText::new`.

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

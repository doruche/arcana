# arcana-diagnostics

`Diagnostic::error` pairs a message with a primary byte range in one input.
Use `display` to borrow the diagnostic and its input context for formatting
with Rust's `Display` trait.

```rust
use arcana_diagnostics::Diagnostic;
use arcana_source::SourceText;

let source = SourceText::new("城市.if");
let error = Diagnostic::error("expected an identifier", 7..9);
assert_eq!(
    error.display("main.arc", Some(&source)).to_string(),
    "main.arc:1:4: error: expected an identifier"
);

let invalid = Diagnostic::error("invalid UTF-8 input", 3..4);
assert_eq!(
    invalid.display("main.arc", None).to_string(),
    "main.arc:3..4: error: invalid UTF-8 input"
);
```

The location uses the line and column at the start of the range.
If the source is unavailable or the offset cannot be mapped, the display uses
the full byte range.
The caller chooses the output destination and supplies any trailing newline.

Use `with_note` to attach related locations in the same input.
Each note follows the primary error on a separate line.
Use `Note::display` to report a related location in another input.
The display escapes control characters and line separators in names and
messages so that each location occupies one line.
Use `single_line` for the same escaping in custom labels.
The original diagnostic and note strings remain unchanged.

`FileError` pairs a filesystem error with the path used for the operation.
Its display uses `display_path` to escape the path in the same way as a
source name.
The path and underlying I/O error remain available to the caller.

```rust
use arcana_diagnostics::FileError;
use std::io;
use std::path::Path;

let path = Path::new("two\nlines.arc");
let failure = FileError::new(path, io::Error::new(io::ErrorKind::NotFound, "missing"));
assert_eq!(failure.path(), path);
assert_eq!(failure.io_error().kind(), io::ErrorKind::NotFound);
assert_eq!(failure.to_string(), r"two\nlines.arc: missing");
```

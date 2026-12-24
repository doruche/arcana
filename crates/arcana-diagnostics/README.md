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

```rust
use arcana_diagnostics::Diagnostic;
use arcana_source::SourceText;

let source = SourceText::new("|x,\r\nx| x");
let error = Diagnostic::error("duplicate parameter 'x'", 5..6)
    .with_note("first parameter 'x' here", 1..2);
assert_eq!(
    error.display("main.arc", Some(&source)).to_string(),
    "main.arc:2:1: error: duplicate parameter 'x'\nmain.arc:1:2: note: first parameter 'x' here"
);
```

Use `Note::display` to report a related location in another input.
For example, a source reference can explain why a different file was read.

```rust
use arcana_diagnostics::Note;
use arcana_source::SourceText;

let source = SourceText::new("  <target>");
let note = Note { message: "referenced here".into(), range: 2..10 };
assert_eq!(
    note.display("entry.arc", Some(&source)).to_string(),
    "entry.arc:1:3: note: referenced here"
);
```

[Source coordinates](../arcana-source/README.md)

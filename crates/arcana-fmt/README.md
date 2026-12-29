# arcana-fmt

Format a single Arcana source unit without resolving names or opening files.
The caller supplies the effective options and owns any file operations.

```rust
use arcana_fmt::{FormatOptions, format};
use arcana_source::SourceText;

let source = SourceText::new("stop(name,next)where{name=\"Meadow\"}");
let output = format(&source, &FormatOptions::default()).unwrap();
assert_eq!(output, "stop(name, next) where { name = \"Meadow\" }\n");
```

## Layout

The default target is 100 display columns with four spaces of indentation.
The width is a preference.
A long identifier, literal or comment may extend past it.
On deeply nested input, indentation stops at the target width or 256 spaces,
whichever comes first.

An explicit trailing comma requests one member per line in a list, record,
call, parameter list or definition block.
Expanded member lists get a trailing comma.
One blank line can separate groups of members.
A line comment retains its text, including trailing spaces.
A comma written after a comment moves next to the preceding member.

```arcana
{
    dock: dock, // departure
    legs: [east, west],
} where {
    dock = <./harbor.arc>,
    east = { distance: 11 },
    west = { distance: 9 },
}
```

The formatter preserves explicit parentheses, declaration order and the
source spelling of names, literals and references.
It copies multiline strings and references verbatim, since their interior
whitespace can affect their meaning.
It keeps a leading UTF-8 signature and ends the file with a line break.
Layout uses the first line ending in whitespace outside tokens, or LF
if there is none.
Formatting the result with the same options leaves it unchanged.

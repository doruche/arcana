# arcana-parser

`Parser::new(&source).parse()` consumes the parser and returns an
`arcana_syntax::ast::Ast` or the first diagnostic.
A successful parse accounts for exactly one expression and the end of input.
The tree retains a shared copy of the `SourceText` handle.
Start at `ast.root()` to inspect nodes and their original spellings.

## Observing tokens

Use `on_token` to inspect tokens during parsing.

```rust
use arcana_parser::Parser;
use arcana_source::SourceText;

let source = SourceText::new("a <= <=foo>");
let mut spellings = Vec::new();
let ast = Parser::new(&source)
    .on_token(|token| spellings.push(token.text()))
    .parse()
    .unwrap();
assert_eq!(spellings, ["a", "<=", "<=foo>"]);
assert_eq!(ast.root().range(), 0..11);
assert_eq!(ast.root().text(), "a <= <=foo>");
```

The observer receives each complete token once, including lookahead that
triggers a syntax error.
Observed tokens borrow the caller's `SourceText` and can outlive the parser.
An unresolved `<` and the end of input produce no events.
For example, in `r.<foo>` the parser expects a field name at `<`.
Only `r` and `.` reach the observer.

## Observing trivia

Use `on_lexeme` for a single stream of tokens, whitespace and line comments.
A successful parse covers the whole source after the optional UTF-8 signature,
including trivia before the expression and after it.
On failure the stream ends after the last complete piece scanned, which can
include lookahead or a comment before a malformed token.

```rust
use arcana_parser::Parser;
use arcana_source::SourceText;
use arcana_syntax::Lexeme;

let source = SourceText::new("x // a name\n");
let mut comments = Vec::new();
Parser::new(&source)
    .on_lexeme(|event| {
        if let Lexeme::LineComment { text, .. } = event {
            comments.push(text);
        }
    })
    .parse()
    .unwrap();
assert_eq!(comments, ["// a name"]);
```

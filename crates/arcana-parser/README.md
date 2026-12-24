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
The parser keeps a single lookahead slot and stops on the first error.

## Scanning and grouping

The internal lexer skips whitespace and `//` line comments between tokens.
It scans a complete identifier before checking for keywords.
Each vertical bar produces one `Pipe` token.
A run of ASCII digits produces one `NumberLiteral`, with any preceding minus
sign in a separate token.

Single-line and multiline strings each produce one `StringLiteral` token
covering the original spelling, including both delimiters.
The scanner validates escapes as it decodes the string.
The resulting value travels with the token through lookahead into the AST.
For multiline strings it locates the closing delimiter first, then checks
each line against its indentation as it decodes the content.
[String literals](../../reference/lexical.md#string-literals)

When the lexer reaches `<`, it consumes that character and leaves the decision
pending in the lookahead slot.
Delimiter checks can inspect the slot while the decision is pending.
At the start of an operand the parser asks the lexer to read through the first
`>`, preserving the intervening text.
After an operand the lexer completes a comparison operator, consuming an
adjacent `=` if present.
In `r.<foo>`, the parser expects a field name and reports the error at `<`.
Only `r` and `.` reach the observer.

A Pratt loop groups operators by binding power.
An explicit stack holds the enclosing expressions waiting for a child.
Each frame supplies the child's minimum binding power and records how to
resume when a delimiter or weaker operator ends that child.
Delimited forms retain their members in source order.
The stack and the syntax node table both grow on the heap.

[Grammar](../../reference/grammar.md) · [Syntax types](../arcana-syntax/README.md)

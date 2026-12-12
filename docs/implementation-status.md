# Implementation status

The current pipeline reads one source unit and ends at its syntax tree.

```text
Input bytes → SourceText → Parser (including lexer) → AST
```

## Frontend

The lexer scans Unicode identifiers, keywords, Boolean and null literals,
arithmetic and comparison operators, and punctuation.
It also recognizes decimal integers and single-line double-quoted strings
with unescaped Unicode content.
Fractional and exponent forms, escapes, and comments remain open.
Token ranges index the original input, including any leading UTF-8 signature.
The lexer preserves each identifier's spelling for later name comparison.
Name resolution and NFC comparison are pending.

The parser borrows the source text and builds an owned syntax tree for a
complete source unit.
It handles calls, field and index access, lambdas, conditionals, scopes, and
source references.
Source references retain their original contents as byte ranges.
Target lookup, lowering, and evaluation are pending.

## CLI

The CLI requires `--emit tokens` or `--emit ast` for a file or standard input.
The first observes complete tokens as the parser reads them.
The second prints the tree after a successful parse.
Both modes stop at the first error.
Scanning and parsing errors identify the input, line, and column.
Decoding errors identify the input and invalid byte range.
[Running the CLI](../crates/arcana-cli/README.md)

## Workspace

| Crate | Responsibility |
| --- | --- |
| [`arcana-source`](../crates/arcana-source/README.md) | UTF-8 validation, byte ranges, and line and column lookup |
| [`arcana-syntax`](../crates/arcana-syntax/README.md) | Token and AST definitions |
| [`arcana-parser`](../crates/arcana-parser/README.md) | Lexical scanning and parsing |
| [`arcana-diagnostics`](../crates/arcana-diagnostics/README.md) | Source diagnostics and display |
| [`arcana-cli`](../crates/arcana-cli/README.md) | Input, output selection, and reporting |

Run `cargo test --workspace --locked` to exercise the frontend.

# Implementation status

The current pipeline reads one source unit and ends at its syntax tree.

```text
Input bytes → SourceText → Parser (including lexer) → AST
```

## Frontend

The lexer scans Unicode identifiers, keywords, Boolean and null literals,
arithmetic and comparison operators, and punctuation.
It skips whitespace and line comments, scans decimal integers, and validates
escapes and indentation in string literals.
Single-line and multiline strings share one token kind.
Token ranges index the original input, including any leading UTF-8 signature.
The lexer preserves each identifier's spelling for later name comparison.

The parser returns an `Ast` that owns the tree for a complete source unit and
borrows the original `SourceText`.
It handles calls, field and index access, lambdas, conditionals, scopes, and
source references.
Token and AST views expose the original text and byte ranges.
Source references also expose their uninterpreted contents.

The parser checks syntax only.
The frontend does not yet resolve names, compare them in NFC, or check for
duplicate bindings and record fields.
Target lookup, lowering, and evaluation are also pending.
[Static semantics](../reference/static-semantics.md)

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
| [`arcana-syntax`](../crates/arcana-syntax/README.md) | Token and AST storage and read-only views |
| [`arcana-parser`](../crates/arcana-parser/README.md) | Lexical scanning and parsing |
| [`arcana-diagnostics`](../crates/arcana-diagnostics/README.md) | Source diagnostics and display |
| [`arcana-cli`](../crates/arcana-cli/README.md) | Input, output selection, and reporting |

Run `cargo test --workspace --locked` to exercise the frontend.

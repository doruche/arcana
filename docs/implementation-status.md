# Implementation status

The lexer scans Unicode identifiers, keywords, Boolean and null literals,
arithmetic and comparison operators, and punctuation.
It also recognizes decimal integers and single-line double-quoted strings
with unescaped Unicode content.
Fractional and exponent forms, escapes, and comments remain open.
Token ranges index the original input, including any leading UTF-8 signature.
The lexer preserves each identifier's spelling for later name comparison.
Name resolution and NFC comparison are pending.

The parser builds a ranged AST for a complete source unit, including calls,
field and index access, lambdas, conditionals, scopes, and source references.
Source reference lookup is pending.

The CLI requires `--emit tokens` or `--emit ast` for a file or standard input.
Both modes stop at the first error.
Scanning and parsing errors identify the input, line, and column.
Decoding errors identify the input and invalid byte range.
[Running the CLI](../crates/arcana-cli/README.md)

Run `cargo test --workspace --locked` to exercise the frontend.

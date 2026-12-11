# Implementation status

The lexer scans Unicode identifiers, keywords, Boolean and null literals,
arithmetic and comparison operators, and punctuation.
It also recognizes decimal integers and single-line double-quoted strings
with unescaped Unicode content.
Fractional and exponent forms, escapes, and comments remain open.
Token ranges index the original input, including any leading UTF-8 signature.
The lexer preserves each identifier's spelling for later name comparison.
Name resolution and NFC comparison are pending.

The CLI can inspect a file or standard input with `arcana lex`.
Scanning errors identify the input, line, and column.
Decoding errors identify the input and invalid byte range.
[Running the CLI](../crates/arcana-cli/README.md)

Run `cargo test -p arcana-lexer --locked` to exercise the
path from input bytes to tokens, including recovery of the original spellings
and byte offsets for malformed UTF-8.

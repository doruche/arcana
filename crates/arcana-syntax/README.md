# arcana-syntax

`Token` is a read-only view of a complete token.
Use `kind()`, `range()`, and `text()` to inspect its classification, original
byte range, and spelling.
The spelling borrows the source and remains available after the observer
returns.

Producers use `token::storage::Token` for scanning and lookahead.
Its `view` method takes the source that yielded the token.
The producer must ensure the range selects the complete token in that source.

[Source coordinates](../arcana-source/README.md)

The `ast` module defines `Expr` and `ExprKind`.
Each expression covers its full spelling, including grouping parentheses.
Member lists retain source order and each occurrence of a name.
The interior range of a source reference addresses its original text.

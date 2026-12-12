# arcana-syntax

`Token` pairs a `TokenKind` with a byte range into the original source unit.
Consumers can classify a token by its kind and recover its spelling by slicing
the source text with its range.

[Source coordinates](../arcana-source/README.md)

The `ast` module defines `Expr` and `ExprKind`.
Each expression covers its full spelling, including grouping parentheses.
Member lists retain source order and each occurrence of a name.
The interior range of a source reference addresses its original text.

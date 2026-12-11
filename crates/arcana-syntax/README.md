# arcana-syntax

`Token` pairs a `TokenKind` with a byte range into the original source unit.
Consumers can classify a token by its kind and recover its spelling by slicing
the source text with its range.

[Source coordinates](../arcana-source/README.md)

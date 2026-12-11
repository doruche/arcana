# arcana-lexer

Construct a `Lexer` with `Lexer::new(&source)` and iterate over its results.
It skips spaces, tabs, and line breaks.
Each token carries a half-open byte range into the original source.
An unsupported character yields a `LexError::UnsupportedCharacter` with its
range, and iteration resumes after that character.
At the end of input, `next()` returns `None`.

The lexer reads a complete identifier before checking its keyword spelling.
It consumes the longest supported comparison or equality operator.
For example, `a!=b` contains one `BangEq` token between two identifiers.
Each vertical bar currently yields a `Pipe` token, including in `||`.
This representation leaves lambda parameter rules to the grammar.

A run of ASCII decimal digits produces one `NumberLiteral`.
The minus sign is a separate token.
A single-line double-quoted string produces one `StringLiteral`, including
both quotes in its range.
The lexer preserves literal spellings for later interpretation.
An unclosed string produces one error from the opening quote to the line
ending or EOF.
A backslash sequence in a closed string yields an unsupported-escape error.
Scanning resumes after the closing quote.

Run `cargo test -p arcana-lexer` to exercise tokenization and source ranges.

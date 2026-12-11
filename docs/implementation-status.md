# Implementation status

The frontend libraries accept UTF-8 source bytes and scan identifier-shaped
words, recognizing the keyword `where`.
Token ranges index the original input, including any leading UTF-8 signature.
The lexer preserves each identifier's spelling for later name comparison.
Name resolution and NFC comparison are pending.

Run `cargo test -p arcana-lexer --test identifiers --locked` to exercise the
path from input bytes to tokens, including recovery of the original spellings
and byte offsets for malformed UTF-8.

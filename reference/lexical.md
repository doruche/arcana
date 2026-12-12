# Lexical structure

## Source encoding

A source unit is UTF-8.
An invalid or incomplete sequence is a source decoding error at the byte offset
where the sequence begins.
One leading U+FEFF (UTF-8 bytes `EF BB BF`) is accepted as a signature and
skipped before scanning.
Byte offsets count from zero in the original input, including the signature.
A token range includes its start and excludes its end.

## Whitespace

Spaces, tabs, and newlines are whitespace.
Between tokens, a line break and any indentation that follows it have the same
grammatical effect as a space.

## Names and literals

Identifiers name bindings, parameters, and record fields.
The first character is an underscore or has the Unicode 17.0.0 property
`XID_Start`.
Each following character has the property `XID_Continue`.
Read the complete name before recognizing a keyword.
For example, `where` is a keyword and `whereabouts` is one identifier.

Name comparison uses Unicode Normalization Form C (NFC).
For example, U+00E9 and U+0065 followed by U+0301 spell the same name.
The token range covers the spelling as written.
String literals admit Unicode text and preserve its code point sequence.
[Unicode identifier properties](https://www.unicode.org/reports/tr31/) ·
[Unicode normalization](https://www.unicode.org/reports/tr15/)

Primitive expressions include numeric, string, Boolean, and null literals.
Examples use small decimal integers such as `42`, double-quoted strings such as
`"Alice"`, and the spellings `true`, `false`, and `null`.
The full literal grammars and comment syntax remain open.
[Names, literals, and comments](open-questions.md#names-literals-and-comments)

## Words and punctuation

| Role | Spellings |
| --- | --- |
| Literal words | `true`, `false`, `null` |
| Scope and conditional | `where`, `if`, `then`, `else` |
| Construction and payload access | `arcanum`, `decipher` |
| Boolean operators | `not`, `and`, `or` |
| Arithmetic | `+`, `-`, `*`, `/`, `%` |
| Comparison and equality | `<`, `<=`, `>`, `>=`, `==`, `!=` |
| Grouping, calls, records, lists, and definition blocks | `(`, `)`, `{`, `}`, `[`, `]` |
| Field access | `.` |
| Separators and definitions | `,`, `:`, `=` |

All word spellings in the table are reserved.
Record field names, including names following a dot, use ordinary identifiers.

Vertical bars delimit lambda parameters.
At the beginning of an expression, `<` opens a source reference.
After a left operand, `<` and `<=` are comparison operators.
[Source references and delimiters](grammar.md#source-units-and-delimited-expressions)

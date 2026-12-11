# Lexical structure

## Whitespace

Spaces, tabs, and newlines are whitespace.
Between tokens, a line break and any indentation that follows it have the same
grammatical effect as a space.

## Names and literals

Identifiers name bindings, parameters, and record fields.
Examples in this reference use names such as `x`, `offset`, and `person`.
Primitive expressions include numeric, string, Boolean, and null literals.
Examples use small decimal integers such as `42`, double-quoted strings such as
`"Alice"`, and the spellings `true`, `false`, and `null`.
The full token grammars, comment syntax, and keyword reservation rules remain
open.
[Names, literals, and comments](open-questions.md#names-literals-and-comments)

## Words and punctuation

| Role | Spellings |
| --- | --- |
| Scope and conditional | `where`, `if`, `then`, `else` |
| Construction and payload access | `arcanum`, `decipher` |
| Boolean operators | `not`, `and`, `or` |
| Arithmetic | `+`, `-`, `*`, `/`, `%` |
| Comparison and equality | `<`, `<=`, `>`, `>=`, `==`, `!=` |
| Grouping, calls, records, lists, and definition blocks | `(`, `)`, `{`, `}`, `[`, `]` |
| Separators and definitions | `,`, `:`, `=` |

Vertical bars delimit lambda parameters.
The spelling `||` introduces a zero-parameter lambda.
The treatment of whitespace between empty parameter delimiters is open.
[Lambda delimiters](open-questions.md#lambda-delimiters)

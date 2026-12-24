# Lexical structure

[Language reference](README.md) · [Examples](conformance/lexical.md)

## Source encoding

A source unit is UTF-8.
An invalid or incomplete sequence is a source decoding error at the byte offset
where the sequence begins.
One leading U+FEFF (UTF-8 bytes `EF BB BF`) is accepted as a signature and
skipped before scanning.
Byte offsets count from zero in the original input, including the signature.
A token range includes its start and excludes its end.

## Whitespace and comments

Spaces, horizontal tabs, and line breaks are whitespace.
LF, CRLF, and CR each count as one line break.
Between tokens, a line break and any indentation that follows it have the same
grammatical effect as a space.

A line comment starts with `//` at a token boundary and extends to the next
line break or the end of the unit.
It has the same grammatical effect as whitespace.
Within a string or a source reference, `//` is part of the content.

## Identifiers

Identifiers name bindings, parameters, and record fields.
The first character is an underscore or has the Unicode 17.0.0 property
`XID_Start`.
Each following character has the property `XID_Continue`.
Read the complete name before recognizing a keyword.
For example, `where` is a keyword and `whereabouts` is one identifier.

Name comparison uses Unicode Normalization Form C (NFC).
For example, U+00E9 and U+0065 followed by U+0301 spell the same name.
The token range covers the spelling as written.
[Unicode identifier properties](https://www.unicode.org/reports/tr31/) ·
[Unicode normalization](https://www.unicode.org/reports/tr15/)

## Literals

The words `true` and `false` denote Booleans.
The word `null` denotes the null value.

### Integer literals

An integer literal consists of one or more ASCII digits (`0` through `9`).
The entire run of digits forms one token, with no limit on its length.
Leading zeros are allowed and the base is always ten.
A preceding minus sign is a separate operator.
[Numbers](dynamic-semantics.md#numbers)

### String literals

A string literal begins with a double quote.
Three consecutive opening quotes introduce a multiline string.
Otherwise, the next unescaped double quote closes the string and the content
must fit on one source line.
Both forms admit Unicode text and the same escape sequences.

### Escape sequences

Each backslash in string content begins one of the following escapes.

| Escape | Character |
| --- | --- |
| `\\` | Backslash |
| `\"` | Double quote |
| `\n` | Line feed (U+000A) |
| `\r` | Carriage return (U+000D) |
| `\t` | Horizontal tab (U+0009) |
| `\0` | Null character (U+0000) |
| `\u{H}` | Unicode scalar value with hexadecimal code point H |

In a Unicode escape, H consists of one to six ASCII hexadecimal digits
(`0` through `9`, `a` through `f`, or `A` through `F`).
Values in U+D800 through U+DFFF and values above U+10FFFF are invalid.
Each escape contributes one character to the value.
For example, `"\\n"` contains a backslash followed by the letter `n`.

### Multiline strings

The opening `"""` must be immediately followed by a line break.
The first unescaped `"""` closes the literal and must be preceded on its
line only by spaces and tabs.
Single and paired double quotes can appear directly in the content.
For example, `\"""` represents three double quotes.

The spaces and tabs before the closing delimiter form the indentation prefix.
Each nonblank content line must begin with that exact sequence of characters.
Remove the prefix once from each such line, keeping any additional indentation.
A line containing only spaces and tabs contributes an empty line, regardless
of its indentation.

The content lines are the lines between the two delimiter lines.
Decode escapes after removing indentation and join the resulting lines with
a single LF between consecutive lines.
With no content lines, the value is the empty string.

```arcana
"""
    First
        Second
    Third
    """
```

This literal has the same value as `"First\n    Second\nThird"`.
[Literal examples](conformance/lexical.md#strings-and-comments)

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
[Source references](grammar.md#source-units-and-delimited-expressions)

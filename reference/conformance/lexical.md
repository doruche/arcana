# Lexical scanning examples

[All examples](README.md) · [Language rules](../lexical.md)

Prefix the UTF-8 text `城市 where whereabouts` with the three bytes `EF BB BF`.
The expected tokens in order are an identifier at `3..9`, the keyword `where`
at `10..15`, and an identifier at `16..27`.
Slicing the input at those ranges yields the original spellings.

Replacing the space after `城市` with the byte `FF` produces a UTF-8 decoding
error at byte offset 9.

In `{ 城市: "杭州", 人口: 42 }`, the quoted text occupies one string token at
`10..18`, and `42` occupies one numeric token at `28..30`.

In `-00042`, the minus sign occupies `0..1` and the decimal integer literal
occupies `1..6`.
The digits denote the number 42.
The digits in `184467440737095516160` form one integer token.

[Source encoding](../lexical.md#source-encoding) ·
[Integer literals](../lexical.md#integer-literals)

## Strings and comments

| Source | Expected result |
| --- | --- |
| `"\u{732B}\n"` | A string containing 猫 followed by LF. |
| `"e\u{301}"` | A string containing U+0065 followed by U+0301. |
| `"\q"` | Invalid escape. |
| `"\u{}"` | Missing hexadecimal digits. |
| `"\u{0000041}"` | Too many hexadecimal digits. |
| `"\u{D800}"` | Invalid Unicode scalar value. |
| `"\u{110000}"` | Invalid Unicode scalar value. |
| `"//"` | One string token. |
| `<a//b>` | One source reference with content `a//b`. |
| `8 / 2 // end` | Three tokens, including the division operator. |

The following list contains two strings with the same value.
The result is unchanged if CRLF or CR replaces each source line break.

```arcana
[
    """
    a\nb
      c

    // d
    """, // first element
    "a\nb\n  c\n\n// d",
]
```

Reducing the indentation of the `a\nb` line to three spaces makes the
literal invalid.
Replacing its four spaces with a tab also makes it invalid.

[Whitespace and comments](../lexical.md#whitespace-and-comments) ·
[String literals](../lexical.md#string-literals)

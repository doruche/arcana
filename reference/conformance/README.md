# Conformance examples

Each case uses one source unit unless it specifies a reference target.
Parsing cases specify acceptance or grouping.
Static semantics cases specify validity after successful parsing.
Evaluation cases specify what to observe and the result or error that
observation requires.

## Lexical scanning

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

### Strings and comments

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

## Parsing

| Source | Expected result |
| --- | --- |
| `[1, 2,]` | Accept a two-element list. |
| `x = 1` | Reject a bare definition as a source unit. |
| `1 < 2 <= 3` | Reject a second unparenthesized operator in the comparison group. |
| `true == true != false` | Reject a second unparenthesized operator in the equality group. |
| `not 1 == 2 and true` | Group as `(not (1 == 2)) and true`. |
| `f().items[i]` | Index the field selected from the call result. |
| `{ if: 1 }` | Reject the keyword as a field name. |
| `r.if` | Reject the keyword after the dot. |
| `\| \| x where {}` | Apply the empty definition block to the zero-parameter lambda. |
| `if p then a where {} else b or c where {}` | Scope the consequent locally and the whole conditional externally. The alternative is `b or c`. |
| `a <= <=std/io.arc>` | Compare `a` with a reference whose content is `=std/io.arc`. |
| `<>` | Accept a reference with empty content. |

The following source must also be rejected.
The newline between the elements cannot supply the missing comma.

```arcana
[1
 2]
```

[Lexical structure](../lexical.md) ·
[Operator grouping](../grammar.md#operators)

## Static semantics

| Source | Expected result |
| --- | --- |
| `if true then 42 else unknown` | Invalid. The unselected branch contains an unbound name. |
| `42 where { unused = unknown }` | Invalid. The unused definition contains an unbound name. |
| `x where { x = 1, x = 2 }` | Invalid. The block defines `x` twice. |
| `\|x, x\| x` | Invalid. The parameter list repeats `x`. |
| `(\|x\| x) where { x = 1 }` | Valid. The parameter shadows the outer definition. |
| `{ x: 1, x: 2 }` | Invalid. The record repeats the field name `x`. |
| `{ x: 1, y: x }` | Invalid. The field named `x` introduces no binding for `x`. |
| `{ x: 1 }.x` | Valid. Neither field name requires a binding. |
| `\|x\| x where { y = x }` | Invalid. The right-hand side of `y` contains an unbound name. |
| `\|x\| (x where { y = x })` | Valid. Both uses of `x` refer to the parameter. |
| `x where { x = y, y = x }` | Valid. The definitions refer to each other. |

In the following cases, replace the identifier `a` with U+00E9 and the
identifier `b` with U+0065 followed by U+0301.
The resulting spellings are equivalent under NFC.

| Source template | Expected result |
| --- | --- |
| `a where { b = 1 }` | Valid. The identifier refers to the definition. |
| `a where { a = 1, b = 2 }` | Invalid. The block repeats a binding name. |
| `\|a, b\| 1` | Invalid. The lambda repeats a parameter name. |
| `{ a: 1, b: 2 }` | Invalid. The record repeats a field name. |

[Static semantics](../static-semantics.md) ·
[Identifiers](../lexical.md#identifiers)

## Source units

Each case asks for the value of `answer` in the following record.
Substitute the expression in the first column for `e`.

```arcana
{ answer: 42, other: e }
```

| Source text for `e` | Target, if any | Expected result |
| --- | --- | --- |
| `1 +` | | Syntax error in the record's unit |
| `unknown` | | Unbound name in the record's unit |
| `decipher 0` | | `42` |
| `<other>` | `1 +` | `42` |
| `<other>` | `unknown` | `42` |
| `<other>` | Missing | `42` |

For the target containing `1 +`, demanding the value of `other` instead
produces a syntax error in the target unit.
For the target containing `unknown`, the same demand fails because the name
is unbound in the target unit.
If the target contains `{ good: 1, bad: decipher 0 }`, reading its `good`
field through the reference yields `1`.

For the next two cases, both occurrences of `<a>` designate the same unit
within one evaluation context.
Observe the Boolean result.

| Source | Target | Expected result |
| --- | --- | --- |
| `<a> == <a>` | `arcanum 1` | `true` |
| `<a>() == <a>()` | `\|\| arcanum 1` | `false` |

For these cases, start from a file named `main`.
Paths are relative to its directory and `alias` is a symbolic link to `a`.
The file `linked` is a hard link to `a` with its own canonical path.

| Entry | Other files | Observation | Expected result |
| --- | --- | --- | --- |
| `<a> == <./a>` | `a` contains `arcanum 1` | Read the Boolean. | `true` |
| `<alias> == <a>` | `a` contains `arcanum 1` | Read the Boolean. | `true` |
| `<linked> == <a>` | `a` contains `arcanum 1` | Read the Boolean. | `false` |
| `{ me: <main> }` | | Inspect the outer kind of `me`. | Record |
| `<b>` | `b` contains `<main>` | Inspect the outer kind. | Cyclic-demand error |
| `<>` | | Inspect the outer kind. | Invalid reference |
| `<absent>` | Only `absent.arc` exists for this name. | Inspect the outer kind. | File lookup error |

[Validity of a unit](../source-units.md#validity-of-a-unit) ·
[Source references](../source-units.md#source-references) ·
[Identity and sharing](../source-units.md#identity-and-sharing)

## Scope and demand

| Source | Observation | Expected result |
| --- | --- | --- |
| `x where { x = y, y = 1, unused = unused }` | Read the number. | `1` |
| `x where { x = y } where { y = 2 }` | Read the number. | `2` |
| `(x where { x = "hello" }) where { x = 2 }` | Read the string. | `"hello"` |
| `(x where { x = x + 1 }) where { x = 1 }` | Read the result. | Cyclic-demand error |
| `if p then 1 else decipher 0 where { p = true }` | Read the number. | `1` |
| `false and (decipher 0)` | Read the Boolean. | `false` |
| `f(decipher 0) where { f = \|x\| 1 }` | Read the number. | `1` |
| `r where { r = { self: r } }` | Inspect the outer kind of the field named `self`. | Record |
| `x where { x = x }` | Inspect the outer kind. | Cyclic-demand error |

The first demand can determine the result or fail before later expressions
are needed.

| Source | Observation | Expected result |
| --- | --- | --- |
| `(\|x\| x)()` | Read the result. | Arity error |
| `(\|\| null)(1 / 0)` | Read the result. | Arity error |
| `(\|x\| \|y\| x)(true)(1 / 0)` | Read the Boolean. | `true` |
| `false + (1 / 0)` | Read the result. | Expected a number on the left |
| `{}.missing + (1 / 0)` | Read the result. | Missing field |

[Conditional and lambda boundaries](../grammar.md#lambdas-and-conditionals) ·
[Demand and sharing](../semantics.md#demand-and-sharing)

## Numbers and collections

| Source | Observation | Expected result |
| --- | --- | --- |
| `184467440737095516160 + 1` | Read the number. | `184467440737095516161` |
| `1 / 3 * 3 == 1` | Read the Boolean. | `true` |
| `-7 % 3` | Read the number. | `-1` |
| `5 % (-3 / 2)` | Read the number. | `1 / 2` |
| `0 % 0` | Read the number. | Zero divisor |
| `[1 / 0, 2][2 / 2]` | Read the number. | `2` |
| `[1][1 / 2]` | Read the number. | Invalid index |
| `[1][-1]` | Read the number. | Invalid index |
| `[1][1]` | Read the number. | Index out of bounds |
| `{ z: 1 / 0, a: 2 }` | Enumerate names. | `z`, `a` |
| `(arcanum { x: 1 }).x` | Read the result. | Expected a record |
| `(decipher (arcanum { x: 1 })).x` | Read the number. | `1` |

[Numbers](../semantics.md#numbers) · [Collections](../semantics.md#collections)

## Arcanum identity

Observe the three Boolean elements of this list in order.
The expected values are `true`, `false`, and `true`.
The alias shares a construction, the separate call generates a fresh identity,
and deciphering the wrapper returns the shared inner Arcanum.

```arcana
[a == alias, a == make(), (decipher wrapper) == a] where {
    make = || arcanum 1,
    a = make(),
    alias = a,
    wrapper = arcanum a,
}
```

For `b where { b = arcanum (decipher b) }`, first observe the outer identity.
Demanding the payload produces a cyclic-demand error.
Observing the outer identity again yields the original identity.

[Arcanums](../semantics.md#arcanums)

## Equality and runtime errors

| Source | Observation | Expected result |
| --- | --- | --- |
| `[1, true] == [1, true]` | Read the Boolean. | `true` |
| `{ x: 1 } == { x: 2 }` | Read the Boolean. | `false` |
| `f == f where { f = \|x\| x }` | Read the Boolean. | Runtime error from function comparison |
| `1 == true` | Read the Boolean. | Runtime error from direct cross-kind comparison |
| `decipher 1` | Inspect the outer kind. | Runtime error from deciphering a number |
| `[1] == [true]` | Read the Boolean. | Cross-kind comparison error |
| `[1 / 0] == []` | Read the Boolean. | `false` |
| `{ b: 2, a: 1 } == { a: 1, b: 2 }` | Read the Boolean. | `true` |
| `{ z: 1 / 0, a: 1 } == { z: 1 / 0, a: 2 }` | Read the Boolean. | `false` |
| `x == y where { x = [x], y = [[y]] }` | Read the Boolean. | `true` |
| `r == r where { r = [r, \|\| 0] }` | Read the Boolean. | Function comparison error |

In the following comparison the inner lists reach the original pair again
through their first elements.
Skip that pair and compare `true` with `false` next.
The result is `false`, leaving both divisions deferred.

```arcana
x == y where {
    x = [[x, true], 1 / 0],
    y = [[y, false], 1 / 0],
}
```

[Equality](../semantics.md#equality) · [Deciphering](../semantics.md#arcanums)

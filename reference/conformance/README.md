# Conformance examples

Each case uses one source unit unless it specifies a reference target.
Parsing cases specify acceptance or grouping.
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

[Source encoding](../lexical.md#source-encoding)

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

## Source units

Each case asks for the value of `answer` in the following record.
Substitute the expression in the first column for `e`.

```arcana
{ answer: 42, other: e }
```

| Source text for `e` | Target, if any | Expected result |
| --- | --- | --- |
| `1 +` | | Syntax error in the record's unit |
| `decipher 0` | | `42` |
| `<other>` | `1 +` | `42` |
| `<other>` | Missing | `42` |

For the target containing `1 +`, demanding the value of `other` instead
produces a syntax error in the target unit.
If the target contains `{ good: 1, bad: decipher 0 }`, reading its `good`
field through the reference yields `1`.

For the next two cases, both occurrences of `<a>` designate the same unit
within one evaluation context.
Observe the Boolean result.

| Source | Target | Expected result |
| --- | --- | --- |
| `<a> == <a>` | `arcanum 1` | `true` |
| `<a>() == <a>()` | `\|\| arcanum 1` | `false` |

[Validity of a unit](../source-units.md#validity-of-a-unit) ·
[Source references](../source-units.md#source-references) ·
[Identity and sharing](../source-units.md#identity-and-sharing)

## Scope and demand

| Source | Observation | Expected result |
| --- | --- | --- |
| `x where { x = y, y = 1, unused = unused }` | Read the number. | `1` |
| `x where { x = y } where { y = 2 }` | Read the number. | `2` |
| `if p then 1 else decipher 0 where { p = true }` | Read the number. | `1` |
| `false and (decipher 0)` | Read the Boolean. | `false` |
| `f(decipher 0) where { f = \|x\| 1 }` | Read the number. | `1` |
| `r where { r = { self: r } }` | Inspect the outer kind of the field named `self`. | Record |
| `x where { x = x }` | Inspect the outer kind. | Cyclic-demand error |

[Conditional and lambda boundaries](../grammar.md#lambdas-and-conditionals) ·
[Demand and sharing](../semantics.md#demand-and-sharing)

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

[Arcanums](../semantics.md#arcanums)

## Equality and runtime errors

| Source | Observation | Expected result |
| --- | --- | --- |
| `[1, true] == [1, true]` | Read the Boolean. | `true` |
| `{ x: 1 } == { x: 2 }` | Read the Boolean. | `false` |
| `f == f where { f = \|x\| x }` | Read the Boolean. | Runtime error from function comparison |
| `1 == true` | Read the Boolean. | Runtime error from direct cross-kind comparison |
| `decipher 1` | Inspect the outer kind. | Runtime error from deciphering a number |

[Equality](../semantics.md#equality) · [Deciphering](../semantics.md#arcanums)

# Static semantics examples

[All examples](README.md) · [Language rules](../static-semantics.md)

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

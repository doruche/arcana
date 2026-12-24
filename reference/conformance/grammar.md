# Parsing examples

[All examples](README.md) · [Language rules](../grammar.md)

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

# Dynamic semantics examples

[All examples](README.md) · [Language rules](../dynamic-semantics.md)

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
[Demand and sharing](../dynamic-semantics.md#demand-and-sharing)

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

[Numbers](../dynamic-semantics.md#numbers) ·
[Collections](../dynamic-semantics.md#collections)

## Core observations

Evaluate each expression with `core = <core/main.arc>`, `list = core.list`
and `record = core.record` in a `where` block.

| Expression | Expected result |
| --- | --- |
| `core.type(arcanum (1 / 0))` | `"arcanum"` |
| `core.type(core.type)` | `"function"` |
| `core.type(core.error("missing"))` | Runtime error with message `missing` |
| `core.require(false, "bad age", 1 / 0)` | Runtime error with message `bad age` |
| `core.require(true, 1 / 0, null)` | `null` |
| `list.length(list.generate(3, 1 / 0))` | `3` |
| `list.generate(1, \|\| 0)[0]` | Arity error |
| `list.concat([[1 / 0], [42]])[1]` | `42` |
| `record.entries({ z: 1 / 0, a: 1 })[0].name` | `"z"` |
| `record.has({ é: 1 / 0 }, "e\u{301}")` | `true` |
| `record.from_entries([{ name: "if", value: 1 / 0 }])` | Invalid field name |
| `core.string.to_code_points("e\u{301}🌍")` | `[101, 769, 127757]` |
| `core.string.from_code_points([55296, 1 / 0])` | Invalid Unicode scalar at index 0 |
| `core.string.concat(["e", "\u{301}"]) == "é"` | `false` |

The following expression yields `true`.
Concatenation reuses both elements of the generated list each time it
occurs, while generation creates a separate identity at each index.

```arcana
ys[0] == ys[2] and ys[0] != ys[1] where {
    list = <core/list.arc>,
    xs = list.generate(2, |i| arcanum i),
    ys = list.concat([xs, xs]),
}
```

[Observations in Arcana](../dynamic-semantics.md#observations-in-arcana) ·
[Strings](../dynamic-semantics.md#strings) ·
[Collections](../dynamic-semantics.md#collections)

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

In the following model `root` has two references to `a`, one through each
field of its payload.
Neither observing the occurrences nor comparing their targets demands
the payload of `a`.
Following the links further would demand that payload and fail.

```arcana
root where {
    a = arcanum (1 / 0),
    shared = [a],
    root = arcanum { first: shared, second: shared },
}
```

[Arcanums](../dynamic-semantics.md#arcanums)

## Equality and runtime errors

| Source | Observation | Expected result |
| --- | --- | --- |
| `[1, true] == [1, true]` | Read the Boolean. | `true` |
| `{ x: 1 } == { x: 2 }` | Read the Boolean. | `false` |
| `f == f where { f = \|x\| x }` | Read the Boolean. | Runtime error from function comparison |
| `f != null where { f = \|x\| x }` | Read the Boolean. | `true` |
| `1 == true` | Read the Boolean. | `false` |
| `1 != "1"` | Read the Boolean. | `true` |
| `decipher 1` | Inspect the outer kind. | Runtime error from deciphering a number |
| `["family", 0] == ["family", "first"]` | Read the Boolean. | `false` |
| `{ a: [null] } != { a: [0] }` | Read the Boolean. | `true` |
| `[1, 1 / 0] == [true, 1 / 0]` | Read the Boolean. | `false` |
| `[1 / 0, true] == [null, 1]` | Read the Boolean. | Zero divisor |
| `(1 == true) or (1 / 0)` | Read the Boolean. | Zero divisor |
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

[Equality](../dynamic-semantics.md#equality) ·
[Deciphering](../dynamic-semantics.md#arcanums)

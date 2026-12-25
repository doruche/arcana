# Source unit examples

[All examples](README.md) · [Language rules](../source-units.md)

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
| `<./other>` | `1 +` | `42` |
| `<./other>` | `unknown` | `42` |
| `<./other>` | Missing | `42` |

For the target containing `1 +`, demanding the value of `other` instead
produces a syntax error in the target unit.
For the target containing `unknown`, the same demand fails because the name
is unbound in the target unit.
If the target contains `{ good: 1, bad: decipher 0 }`, reading its `good`
field through the reference yields `1`.

For the next two cases, both occurrences of `<./a>` designate the same unit
within one evaluation context.
Observe the Boolean result.

| Source | Target | Expected result |
| --- | --- | --- |
| `<./a> == <./a>` | `arcanum 1` | `true` |
| `<./a>() == <./a>()` | `\|\| arcanum 1` | `false` |

For these cases, start from a file named `main`.
Paths are relative to its directory and `alias` is a symbolic link to `a`.
The file `linked` is a hard link to `a` with its own canonical path.

| Entry | Other files | Observation | Expected result |
| --- | --- | --- | --- |
| `<./a> == <././a>` | `a` contains `arcanum 1` | Read the Boolean. | `true` |
| `<./alias> == <./a>` | `a` contains `arcanum 1` | Read the Boolean. | `true` |
| `<./linked> == <./a>` | `a` contains `arcanum 1` | Read the Boolean. | `false` |
| `{ me: <./main> }` | | Inspect the outer kind of `me`. | Record |
| `<./b>` | `b` contains `<./main>` | Inspect the outer kind. | Cyclic-demand error |
| `<>` | | Inspect the outer kind. | Invalid reference |
| `<./absent>` | Only `absent.arc` exists for this name. | Inspect the outer kind. | File lookup error |

## Named dependencies

Suppose `app/main.arc` can use the names `world` and `catalog` for the
same sibling directory, `world/`.
Its file `earth.arc` contains `arcanum null`.
A separate file `app/earth.arc` contains `false`.
The name `unknown` has no mapping in the application.
Observe the result of each entry.

| Entry | Expected result |
| --- | --- |
| `<world/earth.arc> == <catalog/earth.arc>` | `true` |
| `<world/earth.arc> == <../world/earth.arc>` | `true` |
| `<./earth.arc>` | `false` |
| `<earth.arc>` | Invalid reference |
| `<world>` | Invalid reference |
| `<world//earth.arc>` | Invalid reference |
| `<world/../app/earth.arc>` | Invalid reference |
| `<unknown/earth.arc>` | Unavailable dependency |
| `if true then 42 else <unknown/earth.arc>` | `42` |
| `world` | Unbound name in the application |

The same cases apply to an in-memory entry with `app/` as its base
directory.
In particular, `<./main.arc>` still denotes the file `app/main.arc`.
If that file contains `42`, the in-memory expression `<./main.arc> + 1`
yields `43`.
Without a base directory, demanding `<./main.arc>` or `<world/earth.arc>`
produces an invalid reference error.

Now give the application a dependency `lib`.
The library's own `world` points to a different directory whose `earth.arc`
also contains `arcanum null`.
In the library, `query.arc` contains the following expression.

```arcana
|other| <world/earth.arc> == other
```

The application expression `<lib/query.arc>(<world/earth.arc>)` yields
`false`.
The two uses of `world` resolve from different files.
Changing the library's mapping to the application's `world/` makes the
expression yield `true`.

## Native units

Suppose `rt` supplies native units to a library, including the unary function
`type` that reports an argument's outer kind.
An application can refer to that library as `lib` and has no dependency `rt`.
The library file `inspect.arc` contains `<rt/type>`.

| Referring file | Expression | Expected result |
| --- | --- | --- |
| Library | `<rt/type>(<rt/type>)` | `"function"` |
| Library | `<rt/./type>` | Invalid reference |
| Library | `<rt/type>(1 / 0, 0)` | Arity error |
| Library | `<rt/type> == <rt/type>` | Function comparison error |
| Library | `if true then 1 else <rt/missing>` | `1` |
| Application | `<rt/type>` | Unavailable dependency |
| Application | `<lib/inspect.arc>(arcanum (1 / 0))` | `"arcanum"` |

[Validity of a unit](../source-units.md#validity-of-a-unit) ·
[Source references](../source-units.md#source-references) ·
[Named dependencies](../source-units.md#named-dependencies) ·
[Native units](../source-units.md#native-units) ·
[Identity and sharing](../source-units.md#identity-and-sharing)

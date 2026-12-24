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

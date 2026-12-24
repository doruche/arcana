# Source units

[Language reference](README.md) · [Examples](conformance/source-units.md)

A source unit exposes the result of one expression.
That result can be a value of any kind, including a function.
The requested observation determines how much of the result to evaluate.
[Values and observations](dynamic-semantics.md#values-and-observations)

## Validity of a unit

The entire unit must satisfy the rules for source encoding, lexical structure,
grammar, and static semantics.
A violation anywhere in the unit prevents it from exposing a result, even if
the requested observation would leave the offending part unevaluated.
[Source encoding](lexical.md#source-encoding) ·
[Grammar](grammar.md#source-units-and-delimited-expressions) ·
[Static semantics](static-semantics.md)

For example, the missing operand in `{ answer: 42, other: 1 + }` makes the
unit syntactically invalid.
In `{ answer: 42, other: unknown }`, the unbound name `unknown` makes the
unit statically invalid.
Neither unit can supply the value of `answer`.
In `{ answer: 42, other: decipher 0 }`, the unit is valid.
Reading `answer` yields `42`.
The runtime error in `other` arises only when its value is demanded.
[Demand and sharing](dynamic-semantics.md#demand-and-sharing)

## Source references

A source reference is an expression that denotes the result of another
source unit, called its target.
Bindings in each unit remain local to their lexical scopes.
A function obtained through a reference retains the lexical environment of
its definition.
[Reference syntax](grammar.md#source-units-and-delimited-expressions) ·
[Bindings and functions](dynamic-semantics.md#bindings-and-functions)

The reference itself must be well formed in the referring unit.
The target's validity is checked independently.
An undemanded reference cannot cause an observation to fail, even if the
reference cannot be resolved or its target contains errors.
When the reference is demanded, the target must satisfy the same whole-unit
rules as the referring unit.
Demand then extends into the target only as far as the observation requires.

For example, suppose `<./other.arc>` refers to a unit with a syntax error.

```arcana
{ answer: 42, other: <./other.arc> }
```

Reading `answer` yields `42`.
Reading the value of `other` fails with the target's syntax error.
An implementation may discover that error earlier while preserving these
outcomes.

## Local files

A file entry gives its references a filesystem origin.
An in-memory entry without an origin cannot resolve a reference.
The parser preserves the exact content between the angle brackets.
Resolution interprets that content only on demand.
There is no trimming, escape decoding, implicit extension or default file.
Spaces and line breaks in a path are significant.
Empty content and U+0000 are invalid on demand.

| Form | Example | Where lookup starts |
| --- | --- | --- |
| Explicit relative path | `<./city.arc>`, `<../city.arc>` | Directory of the referring file's canonical path |
| Absolute path | `</models/city.arc>` on Unix | The native filesystem root identified by the path |
| Named dependency | `<geo/city.arc>` | The directory bound to `geo` for the referring file |

Native absolute paths and native paths whose first component is `.` or
`..` are file references.
Every other reference must have the form `<name/path>`.
For example, `<city.arc>` has no path after a dependency name and fails
when demanded, even if a sibling named `city.arc` exists.
Use `<./city.arc>` to select that sibling.

A target must resolve to a regular file.
A missing, unreadable or invalid target causes an error on demand.

## Named dependencies

The first slash separates an [identifier](lexical.md#identifiers) from a
nonempty relative path.
Dependency names use NFC comparison and exclude keywords.
The path retains its original spelling.
Before following symbolic links, count each ordinary path component as
one level down and each `..` as one level up.
The count must never go below zero.
After following symbolic links the final canonical file must lie within
the dependency root.
These checks place no restriction on intermediate symbolic link targets.
For example, `<geo/../city.arc>` and `<geo//city.arc>` are invalid.

The resolution environment supplies a mapping from names to directories
for the canonical directory of each referring file.
An unavailable name causes an error on demand.
A dependency name in a reference introduces no lexical binding.
For example, `city where { city = <geo/city.arc> }` binds only `city`.

The target resolves its own references using its own origin.
A closure resolves references in its body from the file defining it.
A deferred argument retains the file containing the call.
These rules hold even when the files use the same name for different
dependencies.
The [project guide](../docs/projects.md) describes how the toolchain
constructs the mapping from local manifests and bundled libraries.

## Identity and sharing

The canonical path identifies the local source unit.
Two paths resolving through symbolic links to the same canonical path
identify one unit.
Different dependency names and file references that lead to the same
canonical path likewise identify one unit.
Separate hard-linked names with distinct canonical paths identify separate
units, each with its own directory for relative references.
These rules assume a stable filesystem.
[Changes during evaluation](open-questions.md#source-units)

One evaluation context starts from one entry and spans all observations of
its result and all source units reached from it.
Starting another evaluation of the same entry creates an independent context.
Within a context, references to the same source unit share the result of its
expression, including references back to the entry.
If the unit exposes `arcanum 1`, all such references observe the same identity.
If it exposes `|| arcanum 1`, the references share the function and each
independently evaluated call creates a fresh identity.
[Arcanums](dynamic-semantics.md#arcanums)

A dependency cycle follows the same
[demand rules](dynamic-semantics.md#demand-and-sharing) as a recursive binding.
For example, a file `a` containing `{ self: <./a> }` can expose a record whose
field refers back to it.
If `a` contains only `<./b>` and `b` contains only `<./a>`, demanding the result
of either file produces a cyclic-demand error.

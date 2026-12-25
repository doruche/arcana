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

A source reference is an expression that denotes the result of a target unit.
The target can be a source unit or a [native unit](#native-units).
Bindings in each unit remain local to their lexical scopes.
A closure obtained through a reference retains the lexical environment of
its definition.
[Reference syntax](grammar.md#source-units-and-delimited-expressions) ·
[Bindings and functions](dynamic-semantics.md#bindings-and-functions)

The reference itself must be well formed in the referring unit.
The target's validity is checked independently.
An undemanded reference cannot cause an observation to fail, even if the
reference cannot be resolved or its target contains errors.
When the reference is demanded, a target with source text must satisfy the
same whole-unit rules as the referring unit.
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

A file's base directory is the directory of its canonical path.
An in-memory entry can be given an explicit base directory.
Its references then use the same resolution environment as a file in that
canonical directory.
Without a base directory an in-memory entry cannot resolve any reference.
The parser preserves the exact content between the angle brackets.
Resolution interprets that content only on demand.
There is no trimming, escape decoding, implicit extension or default file.
Spaces and line breaks in a path are significant.
Empty content and U+0000 are invalid on demand.

| Form | Example | Where lookup starts |
| --- | --- | --- |
| Explicit relative path | `<./city.arc>`, `<../city.arc>` | Base directory of the referring unit |
| Absolute path | `</models/city.arc>` on Unix | The native filesystem root identified by the path |
| Named dependency | `<geo/city.arc>` | The dependency bound to `geo` for the referring unit |

Native absolute paths and native paths whose first component is `.` or
`..` are file references.
Every other reference must have the form `<name/path>`.
For example, `<city.arc>` has no path after a dependency name and fails
when demanded, even if a sibling named `city.arc` exists.
Use `<./city.arc>` to select that sibling.

A file target must resolve to a regular file.
A missing, unreadable or invalid target causes an error on demand.

## Named dependencies

The first slash separates an [identifier](lexical.md#identifiers) from a
nonempty relative path.
Dependency names use NFC comparison and exclude keywords.
The path retains its original spelling.
The resolution environment supplies a mapping from names to directories or
native units for the base directory of each referring unit.
An unavailable name causes an error on demand.
A dependency name in a reference introduces no lexical binding.
For example, `city where { city = <geo/city.arc> }` binds only `city`.

For a directory dependency, the target must stay inside that directory.
Before following symbolic links, count each ordinary path component as
one level down and each `..` as one level up.
The count must never go below zero.
After following symbolic links the final canonical file must lie within
the dependency root.
These checks place no restriction on intermediate symbolic link targets.
For example, `<geo/../city.arc>` and `<geo//city.arc>` are invalid.

The target resolves its own references using its own origin.
A closure resolves references in its body from the unit defining it.
A deferred argument retains the unit containing the call.
These rules hold even when the units use the same name for different
dependencies.
The [project guide](../docs/projects.md) describes how the toolchain
constructs the mapping from local manifests and bundled libraries.

## Native units

A native unit exposes a single function supplied by the runtime.
It has no source text or lexical bindings.
When a dependency supplies native units, the path after its name must
match a unit name exactly.
An unknown path is an invalid reference on demand.
File path equivalences such as removing `./` do not apply.

The resolution environment determines which sources can refer to these units.
For example, the toolchain makes `<native/type>` available to its
[core project](../docs/projects.md#native-units-in-core).
The spelling `native` has no special meaning in the language.
The same name can denote a directory in a different project.
Receiving and calling a function does not require access to its unit.

## Identity and sharing

The canonical path identifies the local source unit.
An in-memory entry has no file identity.
Each file in its base directory identifies a separate unit from the entry.
Two paths resolving through symbolic links to the same canonical path
identify one unit.
Different dependency names and file references that lead to the same
canonical path likewise identify one unit.
Separate hard-linked names with distinct canonical paths identify separate
units, each with its own directory for relative references.
These rules assume a stable filesystem.
[Changes during evaluation](open-questions.md#source-units)

The supplied function identifies a native unit, independently of the
dependency name used to reach it.
Separate calls to the function are separate computations.
As with closures, comparing two functions is an error.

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

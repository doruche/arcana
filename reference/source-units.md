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

A local file entry gives its source references a filesystem origin.
Use the content between the angle brackets as a native path, including any
spaces and line breaks.
There is no trimming, escape decoding or implicit extension.
An empty path or a path containing U+0000 is invalid when demanded.

Resolve a relative path from the directory of the referring unit's
canonical path.
An absolute path identifies its own location.
A target must resolve to a regular file.
A missing, unreadable or invalid target causes an error on demand.
An in-memory entry without a file origin cannot resolve file references.

The canonical path identifies the local source unit.
Two paths resolving through symbolic links to the same canonical path
identify one unit.
Separate hard-linked names with distinct canonical paths identify separate
units, each with its own directory for relative references.
These rules assume a stable filesystem.
[Changes during evaluation](open-questions.md#source-units)

## Identity and sharing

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
For example, a file `a` containing `{ self: <a> }` can expose a record whose
field refers back to it.
If `a` contains only `<b>` and `b` contains only `<a>`, demanding the result
of either file produces a cyclic-demand error.

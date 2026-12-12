# Source units

A source unit exposes the result of one expression.
That result can be a value of any kind, including a function.
The requested observation determines how much of the result to evaluate.
[Values and observations](semantics.md#values-and-observations)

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
[Demand and sharing](semantics.md#demand-and-sharing)

## Source references

A source reference is an expression that denotes the result of another
source unit, called its target.
Bindings in each unit remain local to their lexical scopes.
A function obtained through a reference retains the lexical environment of
its definition.
[Reference syntax](grammar.md#source-units-and-delimited-expressions) ·
[Bindings and functions](semantics.md#bindings-and-functions)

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
[Cross-unit examples](conformance/README.md#source-units)

## Identity and sharing

Within one evaluation context, references to the same source unit share
the result of its expression.
If the unit exposes `arcanum 1`, all such references observe the same identity.
If it exposes `|| arcanum 1`, the references share the function and each
independently evaluated call creates a fresh identity.
[Arcanums](semantics.md#arcanums)

The rules for identifying units, delimiting evaluation contexts, and handling
cycles remain open.
The outcome of demanding a reference to a missing target also remains open.
[Source unit identity](open-questions.md#source-unit-identity)

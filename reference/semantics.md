# Semantics

## Values and observations

A source unit exposes the result of its expression.
Selecting a unit leaves the depth of evaluation to the observation requested.
For example, observing that a result is a list and reading the value of its
first element are distinct demands.

Values have runtime kinds.
The language includes primitive values (numbers, strings, Booleans, and null),
records, lists, functions, and Arcanums.
An operation checks the kinds it requires when demanded.
Applying an operation to an incompatible value produces a runtime error.
[Primitive operations](open-questions.md#primitive-operations)

The arithmetic operators express addition, subtraction, multiplication,
division, and remainder.
Unary minus negates its operand.
The ordering operators express strict and inclusive less-than and greater-than
comparisons and yield Booleans for comparable operands.
Numeric representations, conversions, and exceptional cases remain open.

A record is an open collection of named fields.
Each field can hold a value of any kind.
A list is an ordered sequence of values, can contain repeated elements, and can
mix kinds.
Observing the outer kind of either collection leaves its members deferred.
Field ordering, duplicate fields, and the behavior of index operations remain
open.
[Collections](open-questions.md#collections)

## Bindings and functions

A lexical binding is immutable.
In `result where { ... }`, the result expression and all definitions in the
block have access to the bindings introduced by the block.
Definitions are mutually visible, including forward and recursive references.
Their meaning is independent of textual order.
The scope yields the value of the result expression.
Record field names introduce no lexical bindings.
Duplicate names and the details of nested shadowing remain open.
[Scope and names](open-questions.md#scope-and-names)

Every function is a closure over the lexical environment of its definition.
A call binds parameters to the supplied argument computations.
Arguments are evaluated on demand and repeated uses of a parameter share its
computation.
A function can be passed as an argument, returned, or stored in a collection.
[Function application](open-questions.md#function-application)

## Demand and sharing

Evaluation is call-by-need.
Once a demand establishes a result for a deferred computation, subsequent
references to that computation share the result.
This sharing is observable when evaluation introduces an Arcanum identity.

A conditional demands its condition to select a branch.
With `true` it selects the consequent, and with `false` it selects the
alternative.
Only the selected branch contributes to the result.
Boolean `and` skips the right operand when the left is false.
Boolean `or` skips the right operand when the left is true.
`not` negates a Boolean.
A runtime error in a computation that is never demanded does not arise merely
from the presence of that computation.

Recursive definitions can produce observable values.
For example, `r where { r = { self: r } }` exposes a record whose `self` field
refers to that same record.
Demanding the result of `x where { x = x }` requires the result of the very
computation still being evaluated and produces a cyclic-demand error.
This rule concerns re-entry into an unresolved computation.
Arbitrary recursive calls can diverge.
[Errors and demand](open-questions.md#errors-and-demand)

## Arcanums

Each independently evaluated `arcanum e` introduces a fresh identity and
associates it with an immutable payload.
Any value can serve as the payload, including a function or another Arcanum.
Observing the outer Arcanum does not require recursively evaluating its payload.
References to the result of one shared construction observe the same identity.

`decipher e` demands an Arcanum and returns exactly one layer of payload,
preserving the original Arcanum.
Demanding this operation on any other kind produces a runtime error.
For example, deciphering `arcanum (arcanum 1)` once yields the inner Arcanum.

Programs can recognize an Arcanum by its outer kind, inspect value kinds,
enumerate named record fields and list elements, and read primitive values.
Record enumeration preserves each field's name and associated value.
The surface operations and their precise demands remain open.
[Value observation](open-questions.md#value-observation)

An Arcanum occurring directly in another Arcanum's payload or within its nested
records and lists constitutes a directed reference from the enclosing Arcanum.
Following these references from a selected root defines a graph of reachable
Arcanums, including the root.
Multiple occurrences can refer to the same identity, and references can form
cycles.
Records and lists, including recursive ones, contribute structure along the path
between Arcanums.

## Equality

A demanded direct comparison of different kinds produces a runtime error.
For values of the same kind, `==` follows the rules below.
`!=` inverts a successful equality result and has the same error cases.

| Kind | Equality rule |
| --- | --- |
| Primitive | Compare values of the same kind. Numeric details are open. |
| Arcanum | Compare identities. Payload contents are irrelevant to the comparison. |
| Record | Compare structure using field names and corresponding values. |
| List | Compare lengths and corresponding elements by position. |
| Function | A demanded comparison produces a runtime error, even for two references to the same closure. |

Structural comparison stops demanding members once a difference establishes
inequality.
If it reaches a pair of functions, it produces a runtime error.
Record field order and cross-kind pairs encountered inside a structural
comparison remain open.
[Structural equality](open-questions.md#structural-equality)

## Source references

A source reference denotes the value exposed by another source unit.
Its bindings remain local to their lexical scopes.
A reference can expose any value kind, including a function, and imposes no
default observation depth.

The intended sharing rule is that repeated references to the same unit in one
evaluation context share its result.
A shared function can still generate fresh identities on separate calls.
Which paths designate the same unit, and the extent of an evaluation context,
remain open.
[Source unit identity](open-questions.md#source-unit-identity)

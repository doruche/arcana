# Dynamic semantics

[Language reference](README.md) · [Examples](conformance/dynamic-semantics.md)

## Values and observations

An observation can demand just part of a value.
For example, observing that a result is a list and reading the value of its
first element are distinct demands.
[Source units](source-units.md)

Values have runtime kinds.
The language includes primitive values (numbers, strings, Booleans and null),
records, lists, functions and Arcanums.
An operation checks the kinds it requires when its result is demanded.
A wrong kind produces a runtime error.
There are no implicit conversions between kinds.

A string preserves the sequence of Unicode scalar values obtained by decoding
its literal.
No Unicode normalization applies to string values.
[String literals](lexical.md#string-literals)

## Observations in Arcana

The toolchain supplies these operations as functions in the
[core library](../library/core/README.md).
Here `core` denotes `<core/main.arc>`, an ordinary record obtained through
a [named dependency](source-units.md#named-dependencies).

`core.type(x)` demands only the outer value of `x`.
It returns one of `"null"`, `"boolean"`, `"number"`, `"string"`, `"list"`,
`"record"`, `"function"` or `"arcanum"`.
It leaves members, function bodies and Arcanum payloads deferred.
An error establishing the outer value still propagates.

`core.error(message)` demands a string and raises a runtime error carrying
that message.
The error follows the usual [demand rules](#demand-and-sharing).
For example, `core.require(condition, message, value)` behaves as
`if condition then value else core.error(message)`.

## Numbers

There is one numeric kind.
Its values are exact rational numbers, including integers.
An integer literal denotes its full decimal value.
Division can introduce a fraction, so `1 / 3 * 3 == 1` yields `true`.
Arithmetic never silently rounds or wraps.
There are no infinities or NaN values.

The arithmetic operators require numeric operands.
Unary `-` negates its operand.
Binary `+`, `-`, `*` and `/` perform addition, subtraction, multiplication and
division.
For `a % b`, truncate the quotient `a / b` toward zero to obtain an integer
`q`.
The remainder is `a - q * b`.
For example, `-7 % 3` is `-1` and `5 % (3 / 2)` is `1 / 2`.
Both `/` and `%` produce a runtime error for a zero divisor.

The ordering operators `<`, `<=`, `>` and `>=` compare numbers by mathematical
value and return Booleans.
Other kinds do not support ordering.

## Strings

`core.string.to_code_points(s)` returns the integer value of each Unicode
scalar in order.
`core.string.from_code_points(xs)` demands those integers in index order.
An integer outside U+0000 through U+10FFFF, a surrogate (U+D800 through
U+DFFF) or a fractional number produces a runtime error.
`core.string.concat(strings)` demands each string in list order and appends
its scalars unchanged.
Neither operation normalizes the result or substitutes a replacement
character for an invalid scalar.

## Collections

A record is an open collection of named fields.
A list is an ordered sequence of elements and can contain repeated values.
Any member can have any kind.
Observing the outer collection, its size or its member names and positions
leaves the members deferred.
Repeated access to a member of the same collection shares its computation.

Record enumeration follows field construction order.
For a record literal this is source order.
Field lookup uses [NFC name comparison](lexical.md#identifiers).
Demanding `r.name` first demands a record, then the selected field.
A missing field produces a runtime error.
Field access on an Arcanum requires explicit deciphering, as in
`(decipher a).name`.

Demanding `xs[i]` first demands a list, then its index, then the selected
element.
The index must be a nonnegative integer smaller than the length of the list.
The first index is zero.
An invalid index or one outside the list produces a runtime error.

`core.list.length(xs)` demands the list and returns its length.
`core.list.generate(n, f)` first requires a nonnegative integer length
representable on the host.
Constructing the list leaves `f` deferred.
Each element is a separate shared computation of `f(i)` at its index `i`.
`core.list.concat(xss)` demands each input list in order to establish the
combined length, which must also be representable.
The result shares the elements of its inputs.

`core.record.entries(r)` returns a list of records with fields `name`
and `value` in enumeration order.
Each name is an NFC string and each value shares the corresponding field.
`core.record.from_entries(xs)` demands the entries in list order.
Each must be a record containing both fields.
Its name must be a string spelling an identifier, unique after NFC
normalization.
The result shares each entry's `value` without demanding it.
`core.record.has(r, name)` and `core.record.get(r, name)` demand a record
and a string in that order and use the same field comparison as `r.name`.
The first returns a Boolean without reading the field.
The second demands the field or reports a missing field.

## Bindings and functions

A lexical binding is immutable.
Each definition in a `where` block binds its name to the deferred computation
of its right-hand side.
Every right-hand side and the result expression use the environment containing
all the bindings in that block.
[Lexical scopes](static-semantics.md#lexical-scopes)

A lambda produces a closure over the lexical environment of its definition.
A [native unit](source-units.md#native-units) also supplies a function.
A function can be passed as an argument, returned or stored in a collection.
A demanded call first demands the callee and checks that it is a function.
The number of arguments must match the number of parameters exactly.
An arity mismatch produces a runtime error before any arguments are demanded.
A zero-parameter lambda is a function and `f()` calls it.

Calling a closure evaluates its body in the captured environment extended
with fresh bindings for its parameters.
Calling a native function performs its operation, demanding arguments as
required by that operation.
Each argument retains the caller's lexical environment and source unit.
Repeated uses of one argument share its computation in either kind of call.
A call that returns a function can be followed by another call.
In `f(x)(y)` each call checks its own argument count.

## Demand and sharing

Evaluation is call-by-need.
Once a demand establishes a result for a deferred computation, subsequent
demands for that computation share the result.
A failed computation retains its error.
Failure leaves previously established results available for observation and
does not affect independent computations.
[Sharing across source references](source-units.md#identity-and-sharing)

A conditional requires a Boolean condition.
With `true` it selects the consequent, and with `false` it selects the
alternative.
Only the selected branch contributes to the result.
The operands of `not`, `and` and `or` must be Boolean when demanded.
`not` negates a Boolean.
`and` skips the right operand when the left is false.
`or` skips the right operand when the left is true.

Binary operations demand the left operand before the right.
If the operation requires a particular kind, the left operand must have
that kind before evaluation proceeds to the right.
An error ends the current demand immediately.
For example, `false + (1 / 0)` fails because the left operand is a Boolean.
A runtime error in a computation that is never demanded does not arise merely
from the presence of that computation.

Recursive definitions can produce observable values.
For example, `r where { r = { self: r } }` exposes a record whose `self` field
refers to that same record.
Demanding `x where { x = x }` re-enters a computation still establishing its
result and produces a cyclic-demand error.
The error identifies the unfinished computation.
Arbitrary recursive calls can diverge without re-entering an unfinished
computation.

## Arcanums

Each independently evaluated `arcanum e` introduces a fresh identity and
associates it with an immutable payload.
Any value can serve as the payload, including a function or another Arcanum.
Construction leaves the payload deferred.
References to the result of one shared construction observe the same identity.

`decipher e` demands an Arcanum and returns exactly one layer of payload,
preserving the original Arcanum.
Demanding this operation on any other kind produces a runtime error.
For example, deciphering `arcanum (arcanum 1)` once yields the inner Arcanum.

In `b where { b = arcanum (decipher b) }` the outer Arcanum is available.
Demanding its payload re-enters that same unfinished payload computation.
The resulting cyclic-demand error leaves the outer identity observable.

A consumer can recognize an Arcanum by its outer kind and obtain a reference
to the payload without demanding it.
Arcana programs can recognize the same value with `core.is_arcanum(x)`
and use `decipher` when they need the payload.

An Arcanum occurring directly in another Arcanum's payload or within its nested
records and lists constitutes a directed reference from the enclosing Arcanum.
Following these references from a selected root defines a graph of reachable
Arcanums, including the root.
Multiple occurrences can refer to the same identity, and references can form
cycles.
Records and lists, including recursive ones, contribute structure along the path
between Arcanums.

Distinct paths through a payload identify separate occurrences even if
they reach the same Arcanum through a shared collection.
For example, in `arcanum { first: x, second: x }` with `x = [a]`, the paths
through `first` and `second` give two occurrences of `a`.
A recursive collection can give rise to infinitely many such paths.
The [standard library](../library/std/README.md) provides a path
representation and traversal policies for these observations.

## Equality

Each comparison demands the two outer values in left-to-right order.
An error establishing either value ends the comparison.
Values of different kinds are unequal, including when one is a function.
For example, `f != null` is true when `f` is a function.
For values of the same kind, `==` follows the rules below.
`!=` inverts the result of the entire comparison and has the same error cases.

| Kind | Equality rule |
| --- | --- |
| Null | Equal to null. |
| Boolean | Compare truth values. |
| Number | Compare mathematical values. |
| String | Compare the sequences of Unicode scalar values. |
| Arcanum | Compare identities without demanding payloads. |
| Record | Compare the sets of field names, then corresponding values. |
| List | Compare lengths, then corresponding elements. |
| Function | Comparing two functions produces a runtime error, even for two references to the same function. |

When both values are records or both are lists, structural comparison checks
the entire shape before demanding any members.
A different length or field set establishes inequality immediately.
Otherwise lists compare in increasing index order.
Records compare in lexicographic order of the Unicode scalar values of
their NFC field names, independently of enumeration order.
Apply the same equality rules to each member pair, including the rule for
different kinds, and finish that comparison before advancing to the next.
Stop at the first difference or error.

During one structural comparison, expand each ordered pair of collections
once, starting with the outer pair.
Revisiting the same two constructions through any aliases skips that pair
and continues with the remaining members.
This compares finite cycles by their unfolding.
For example, `x == y where { x = [x], y = [[y]] }` is true.
Even a collection compared with itself must be expanded on the first visit.
Thus `r == r where { r = [r, || 0] }` reaches a function comparison and fails.
A separate equality expression starts a new comparison.
A computation that keeps producing fresh collections can cause comparison
to diverge.

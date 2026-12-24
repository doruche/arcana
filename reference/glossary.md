# Glossary

## Arcanum

A value with a distinct identity and an immutable payload.
Two Arcanums compare equal exactly when they have the same identity.
[Arcanums](dynamic-semantics.md#arcanums)

## Argument

A computation supplied to a function in a call.
An argument expression retains the environment of the call.
[Bindings and functions](dynamic-semantics.md#bindings-and-functions)

## Binding

An immutable association between a name and a computation in a lexical scope.
[Lexical scopes](static-semantics.md#lexical-scopes) ·
[Bindings and functions](dynamic-semantics.md#bindings-and-functions)

## Call-by-need

An evaluation strategy that defers a computation until its result is needed
and shares the result across subsequent demands.
[Demand and sharing](dynamic-semantics.md#demand-and-sharing)

## Closure

A function together with the lexical environment of its definition.
[Bindings and functions](dynamic-semantics.md#bindings-and-functions)

## Computation

A unit of evaluation that may be deferred, such as an expression in a
particular environment or a call that produces a list element.
Separate calls to a function can give rise to distinct computations of the
same body expression.
[Demand and sharing](dynamic-semantics.md#demand-and-sharing)

## Construction

The evaluation of `arcanum e` that introduces a fresh Arcanum identity and
associates it with the payload given by `e`.
[Arcanums](dynamic-semantics.md#arcanums)

## Cyclic demand

A demand that re-enters a computation while that computation is still
establishing the requested result.
[Demand and sharing](dynamic-semantics.md#demand-and-sharing)

## Deciphering

The operation `decipher e` that obtains one layer of an Arcanum's payload.
[Arcanums](dynamic-semantics.md#arcanums)

## Definition

A `name = expression` entry in a `where` block that introduces a binding.
[Grammar](grammar.md#source-units-and-delimited-expressions)

## Demand

A need for information about a computation's result that may cause evaluation.
Selecting a conditional branch, for example, demands the condition's Boolean
value.
[Demand and sharing](dynamic-semantics.md#demand-and-sharing)

## Element

A member of a list at a particular position.
[Collections](dynamic-semantics.md#collections)

## Evaluation

The process of obtaining the information required by a demand.
[Demand and sharing](dynamic-semantics.md#demand-and-sharing)

## Evaluation context

One entry and the observations of its result, including all units
reached from it.
References to the same unit share its result within that context.
[Identity and sharing](source-units.md#identity-and-sharing)

## Expression

A syntactic form that denotes a computation in an environment.
[Grammar](grammar.md)

## Field

A named member of a record.
Its name identifies the member without introducing a lexical binding.
[Record fields](static-semantics.md#record-fields)

## Function

A callable value with a fixed number of parameters.
It can be a closure or a function provided by a native unit.
[Bindings and functions](dynamic-semantics.md#bindings-and-functions)

## Identifier

A name used for a binding, a reference to a binding, or a record field.
[Identifiers](lexical.md#identifiers)

## Identity

The distinguishing property an Arcanum acquires at construction.
Every reference to the same Arcanum preserves that identity.
[Arcanums](dynamic-semantics.md#arcanums)

## List

An ordered sequence of elements whose values can have different kinds.
[Collections](dynamic-semantics.md#collections)

## Name resolution

The association of an identifier used as an expression with its lexical
binding.
[Name resolution](static-semantics.md#name-resolution-and-shadowing)

## Native unit

A unit that exposes a function supplied by the runtime without source text.
[Native units](source-units.md#native-units)

## Number

An exact rational value, including any integer.
[Numbers](dynamic-semantics.md#numbers)

## Observation

A request for specific information about a value, such as its kind or the
value of a particular field.
One observation can give rise to several demands.
[Values and observations](dynamic-semantics.md#values-and-observations)

## Parameter

A name in a lambda's parameter list that receives a binding when the function
is called.
[Lambdas and conditionals](grammar.md#lambdas-and-conditionals)

## Payload

The immutable value associated with an Arcanum.
Its evaluation can remain deferred after construction.
[Arcanums](dynamic-semantics.md#arcanums)

## Record

An open collection of named fields.
[Collections](dynamic-semantics.md#collections)

## Scope

The region of source text in which a binding can be referenced unless
shadowed.
[Lexical scopes](static-semantics.md#lexical-scopes)

## Shadowing

An inner binding hiding an outer binding of the same name within the inner
scope.
[Name resolution](static-semantics.md#name-resolution-and-shadowing)

## Sharing

The reuse of a computation's result across demands for that computation.
[Demand and sharing](dynamic-semantics.md#demand-and-sharing)

## Source reference

An expression denoting the result exposed by a source or native unit.
[Source references](source-units.md#source-references)

## Source unit

A unit of source text containing exactly one expression and exposing its
result.
[Source units](source-units.md)

## Static semantics

The rules governing bindings and field names that a source unit must satisfy
independently of evaluation.
[Static semantics](static-semantics.md)

## Unit

A source or native unit that exposes one result to its callers.
[Source references](source-units.md#source-references)

## Value

The result of a computation.
A value can contain members whose computations remain deferred.
[Values and observations](dynamic-semantics.md#values-and-observations)

## Value kind

The runtime category of a value, such as a number, a record, or an Arcanum.
[Values and observations](dynamic-semantics.md#values-and-observations)

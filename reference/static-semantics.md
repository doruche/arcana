# Static semantics

[Language reference](README.md) · [Examples](conformance/static-semantics.md)

The rules in this chapter apply to the entire expression of a source unit,
including parts that evaluation may never demand.
All name comparisons use Unicode Normalization Form C (NFC).
[Validity of a unit](source-units.md#validity-of-a-unit) ·
[Identifiers](lexical.md#identifiers)

## Lexical scopes

Each `where` block introduces a lexical scope, as does each lambda.
The names of definitions within one block must be unique.
The names of parameters within one lambda must also be unique.

In `result where { ... }`, the scope of every definition includes the result
expression and the right-hand side of every definition in the block, including
its own.
Definitions can refer to one another in any order.
For example, in `x where { x = y, y = 1 }`, the use of `y` in the first
definition refers to the second definition.

A lambda's parameters are in scope throughout its body.
In `(|x| x)(x)`, the body refers to the parameter and the argument requires
an enclosing binding for `x`.
In `|x| x where { y = x }`, the use in the definition of `y` is unbound.
The trailing block encloses the entire lambda.
Moving the block inside the body as `|x| (x where { y = x })` puts the
definition in the parameter's scope.
[Lambdas and conditionals](grammar.md#lambdas-and-conditionals)

## Name resolution and shadowing

Every identifier used as an expression must resolve to a binding in the same
source unit.
Resolution starts in the innermost enclosing scope and proceeds outward until
it finds a binding with the same name.
If no scope supplies a binding, the name is unbound and the unit is invalid.

An inner binding shadows any outer binding of the same name.
In `(x where { x = x + 1 }) where { x = 1 }`, both uses of `x` refer to the
inner definition.
The unit is valid, but demanding its result produces a cyclic-demand error.
[Demand and sharing](dynamic-semantics.md#demand-and-sharing)

## Record fields

Field names must be unique within each record literal.
A field name introduces no lexical binding.
The name following a dot selects a field and requires no lexical binding.

In `{ x: x }.x where { x = 1 }`, only the field's value expression refers to
the binding introduced by `where`.
In `{ x: 1, y: x }`, the use of `x` in the value of `y` is unbound.

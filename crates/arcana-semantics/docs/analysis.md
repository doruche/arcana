# Resolving names and building Bound IR

[`analyze`](../src/lib.rs) walks one
[syntax tree](../../arcana-syntax/README.md) twice.
The first walk resolves every lexical use and checks uniqueness.
Only a successful check starts the second walk, which emits expressions
for the [Bound IR unit](../../arcana-bound/README.md).

## Resolving names

Consider the four uses of `x` and `y` in this expression.

```arcana
(|x| [x, y])(x) where { y = x, x = 1 }
```

| Occurrence | Selected declaration |
| --- | --- |
| First list element | Parameter `x` |
| Second list element | Definition `y` |
| Call argument | Definition `x` |
| Right-hand side of `y` | Definition `x` |

The [resolver](../src/resolve.rs) reserves binding IDs for all declarations
on entering a lambda or `where`.
Both definitions are visible before the walk enters the call or visits
either definition value.
The [scope table](../src/scopes.rs) maps each normalized name to its
nearest declaration.
Entering the lambda replaces the definition of `x` in this table.
Leaving the lambda restores that definition before the argument is visited.

Each lexical identifier occupies a distinct source range in this tree.
The resolver records the selected binding ID at each declaration and use.
Field names and selectors introduce no bindings.
Each record has a separate check for duplicate field names.

A duplicate leaves the first declaration visible while the resolver checks
the remaining expressions, including the duplicate's value.
Since declarations can be checked before earlier uses in the source,
the resolver sorts diagnostics by their starting offset before returning.
[Static semantics](../../../reference/static-semantics.md) ·
[Resolution tests](../tests/resolution.rs)

## Lowering expressions

The [second walk](../src/lower.rs) processes expressions on exit.
An `ExprMap` associates each syntax occurrence with its Bound IR expression ID.
A call retrieves the callee and each argument by syntax node, preserving
argument order.
A grouping node reuses the inner ID.
Bound IR preserves the grouping through the tree shape and keeps the inner
expression's precise range.

At a reference the walk reads the binding ID recorded for that range.
At a lambda or `where` it completes the reserved bindings, attaching
each definition's value expression.
A reference can therefore point to a declaration whose value comes later
or refers back to the same binding.
[Expression tests](../tests/expressions.rs)

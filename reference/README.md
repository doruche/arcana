# Arcana Language Reference

**v0.0.1**

Arcana is a lazy, dynamically typed expression language for semantic modeling
and computation.
Each source unit exposes the result of one expression.
The same expression can support different observations, such as reading one
field of a record or comparing the identities of two Arcanums.

The [glossary](glossary.md) defines the terms used throughout this reference.

## Chapters

1. [Lexical structure](lexical.md) describes tokens, literal values, whitespace,
   and comments.
2. [Grammar](grammar.md) describes how tokens form expressions, how operators
   group, and where scopes begin and end.
3. [Static semantics](static-semantics.md) defines lexical scopes, name
   resolution, and uniqueness rules for bindings and record fields.
4. [Source units](source-units.md) describes how units compose and when an
   error in one unit affects an observation in another.
5. [Dynamic semantics](semantics.md) defines the values and errors observable
   when a program is evaluated on demand.

[Conformance examples](conformance/README.md) illustrate parsing, static
validity, and the expected outcomes of observations.
The chapters define the rules illustrated by those examples.

## Version

During initial development, the reference may evolve under v0.0.1.
A Git revision identifies the exact text.
Unresolved rules and candidate spellings are listed in
[Open questions](open-questions.md).

When a question is resolved, update the relevant chapter, remove the question,
and add or revise a conformance example where the decision has an observable
consequence.

# Arcana language reference

Each source unit exposes the result of one expression.
An observation requests information about that result, such as the value of
a field or the identity of an Arcanum.
The [glossary](glossary.md) defines the terms used in the chapters below.

| Chapter | Scope |
| --- | --- |
| [Lexical structure](lexical.md) | Source encoding, tokens and literals |
| [Grammar](grammar.md) | Expressions, grouping and precedence |
| [Static semantics](static-semantics.md) | Scopes, name resolution and uniqueness |
| [Source units](source-units.md) | File and dependency references, native units, validity and sharing |
| [Dynamic semantics](dynamic-semantics.md) | Values, demand, identity, equality and runtime errors |

The chapters define the language rules.
[Conformance examples](conformance/README.md) illustrate how those rules
apply to particular inputs and observations.
[Open questions](open-questions.md) identify rules still to be specified.

During initial development, the reference may evolve under v0.0.1.
A Git revision identifies the exact text.

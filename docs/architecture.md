# Toolchain architecture

## Frontend

The target layout is a Rust workspace with three frontend crates under
`crates/`.

| Crate | Responsibility |
| --- | --- |
| `arcana-syntax` | Defines the syntax representation that the parser produces and later stages read. |
| `arcana-lexer` | Reads source text and identifies tokens and their locations. |
| `arcana-parser` | Groups tokens according to the grammar, builds the syntax tree, and reports syntax errors. |

Source locations are an early interface decision.
For example, if a list is missing a comma, the parser can use the next token's
location to report where it expected the separator.
The first diagnostic that goes from source text to CLI output will help settle
how the lexer and parser exchange locations.
[Conformance examples](../reference/conformance/README.md#parsing)

## Evaluation and consumers

The runtime manages evaluation and shares results across demands on the same
computation.
A consumer, such as a REPL or builder, chooses what to observe and when its work
is complete.
The CLI connects these workflows to the user.
[Demand and sharing](../reference/semantics.md#demand-and-sharing)

Consider a REPL inspecting this record.

```arcana
{ answer: 42, other: x } where { x = x }
```

The user can inspect the record and read `answer` as `42`.
Requesting the value of `other` raises a cyclic-demand error.
The runtime interface must let the REPL return to the same record and make each
request independently.

One candidate interface gives the consumer an opaque handle to a computation.
A useful trial is to retain a handle to the record across REPL requests, select
a field, and read its value.
This exercises the ownership and lifetime of both the record and the selected
field.
The Rust interface remains open.

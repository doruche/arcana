# Toolchain architecture

## Frontend

The frontend uses a Rust workspace with crates under `crates/`.

| Crate | Responsibility |
| --- | --- |
| `arcana-source` | Validates source text and defines byte ranges within a source unit. |
| `arcana-syntax` | Defines tokens and syntax trees with source ranges. |
| `arcana-parser` | Scans tokens, groups expressions, and reports lexical and syntax errors. |
| `arcana-diagnostics` | Represents a source error with a message and a primary byte range. |
| `arcana-cli` | Reads inputs, selects the requested output, and displays diagnostics. |

The parser borrows a source unit and returns an owned syntax tree.
Its internal lexer and the parser share a single scanning process.
The CLI observes complete tokens during parsing or prints the resulting tree.
[Parser interface](../crates/arcana-parser/README.md)

Tokens and expressions carry half-open byte ranges in the original input,
including any leading UTF-8 signature.
Consumers recover spellings by slicing the same source unit.
The tree stores both the full range of a source reference and the range of its
contents.
The resolver interprets the contents in the context of the referring unit.

The CLI associates the input name with each diagnostic and converts byte offsets
to line and column positions.
Decoding failures use byte ranges because the source text is unavailable.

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

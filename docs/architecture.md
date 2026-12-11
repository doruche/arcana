# Toolchain architecture

## Frontend

The frontend uses a Rust workspace with crates under `crates/`.

| Crate | Responsibility |
| --- | --- |
| `arcana-source` | Validates source text and defines byte ranges within a source unit. |
| `arcana-syntax` | Defines tokens and their ranges for use across frontend stages. |
| `arcana-lexer` | Reads source text and identifies tokens and their locations. |
| `arcana-diagnostics` | Represents a source error with a message and a primary byte range. |
| `arcana-cli` | Reads inputs, runs inspection commands, and displays results and diagnostics. |
| `arcana-parser` | Groups tokens according to the grammar, builds the syntax tree, and reports syntax errors. |

The lexer takes a borrowed source unit and returns tokens with half-open byte
ranges into the original input.
Callers can recover the exact spelling by slicing the source at a token's
range, including when the input has a leading UTF-8 signature.
A range is relative to one source unit.
The CLI associates the input name with decoding and scanning diagnostics when
displaying them.
Both paths use original byte ranges, including when decoding fails before a
source unit can be constructed.
The parser is a planned consumer of these tokens.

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

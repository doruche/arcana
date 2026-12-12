# Toolchain architecture

## Overview

The toolchain can process each source unit independently.
The frontend parses and checks the unit's entire expression.
During evaluation, demand for a source reference can start the same process
for another unit.
A consumer chooses which parts of a value to observe.

The [implementation status](implementation-status.md) describes the pipeline
available today.

## Source units

The syntax tree preserves the ranges of a source reference and its contents.
Later stages need enough information to interpret those contents in the
context of the referring unit.
When evaluation reaches a demand for the reference, the runtime can request
the target and trigger the same processing steps used for the entry unit.

Tools can also analyze dependencies ahead of evaluation.
The language reference defines when errors discovered during that analysis
can affect an observation.
[Source units](../reference/source-units.md#source-references)

## Frontend

The frontend works from the source text of a single unit.
Parsing produces a syntax tree with source ranges.
Static analysis resolves each identifier expression to a parameter or a
`where` definition, reporting unbound names.
It checks for duplicate bindings within each scope and duplicate fields
within each record literal.
These checks use NFC for name comparison and require no access to the
targets of source references.
[Static semantics](../reference/static-semantics.md)

## Middle end and execution

The middle end prepares a unit's expressions and bindings for execution.
For example, lowering could replace a name with a reference to its binding
while retaining the original range for diagnostics.
Name resolution and lowering could share a traversal.

The choice of execution model will guide the design of intermediate
representations and whether a separate compiler backend is useful.

## Evaluation and consumers

The runtime manages evaluation and shares results across demands on the same
computation.
The runtime maintains this sharing independently of any reuse of parsed or
lowered units.
A consumer, such as a REPL or builder, chooses what to observe and when its work
is complete.
[Demand and sharing](../reference/semantics.md#demand-and-sharing) ·
[Source unit sharing](../reference/source-units.md#identity-and-sharing)

Consider a REPL inspecting this record.

```arcana
{ answer: 42, other: x } where { x = x }
```

The user can inspect the record and read `answer` as `42`.
Requesting the value of `other` raises a cyclic-demand error.
The runtime interface must let the REPL return to the same record and make each
request independently.

One possible interface gives the REPL an opaque handle to the record that it
can retain across requests.

## Driver

The driver coordinates the work needed for a requested output.
For example, syntax inspection ends after parsing the selected unit.
A dependency checker could follow source references explicitly, while an
interactive session could load units as evaluation demands them.

## Shared infrastructure

Tokens and expressions carry half-open byte ranges in the original input,
including any leading UTF-8 signature.
Consumers recover spellings by slicing the same source unit.
[Source coordinates](../crates/arcana-source/README.md)

Each stage supplies a diagnostic message and a primary byte range.
The CLI provides the input name and available source text to the diagnostic
formatter, then writes the result to stderr.
The formatter uses line and column positions when available and falls back to
byte ranges for decoding failures.
[Diagnostic display](../crates/arcana-diagnostics/README.md)

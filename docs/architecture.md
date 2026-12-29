# Toolchain architecture

The [CLI](../crates/arcana-cli/README.md#checking-and-inspecting-a-source-unit)
and [Rust library](../crates/arcana/README.md) share a frontend.
The frontend processes one source unit at a time.
The library keeps the compiled unit and returns an `Evaluation` with a
handle to its deferred root.
Only observation starts evaluation.

```text
SourceText → Parser → Ast → analyze → Bound IR → lower → Computation IR
                │      │                 │                    │
                ↓      ↓                 ↓                    ├──→ computation
             tokens   ast             bound                   ↓
                                                        Evaluation
                                                              │ observe
                                                              ↓
                                                             View
```

The CLI's `inspect` command can show tokens, the AST or either IR.
Token inspection observes the parser as it runs, so tokenization can depend
on the syntactic context.
`check` and `inspect bound` stop after static analysis.
`inspect computation` also lowers the checked unit.
The [CLI printers](../crates/arcana-cli/src/inspect.rs) assign labels within
each listing using the read-only syntax and IR interfaces.
The runtime keeps no display tables.

The [formatter](../crates/arcana-fmt/README.md) uses the same parser.
It observes tokens and trivia in source order and uses the AST to choose
break points and indentation.
The CLI selects files, reads project settings and writes changes.
Neither name resolution nor evaluation participates in formatting.

## Representations and passes

Consider a list that uses the same definition twice and calls a function
directly for its last member.

```arcana
[a, a, make()] where { a = make(), make = || arcanum 0 }
```

| Representation | What it tells us |
| --- | --- |
| [Syntax tree](../crates/arcana-syntax/README.md) | The two occurrences of `a` in the list have distinct positions and the same spelling. |
| [Bound IR](../crates/arcana-bound/README.md) | Both occurrences refer to one declaration of `a`, and both calls refer to one declaration of `make`. |
| [Computation IR](../crates/arcana-computation/README.md) | Building the list forwards the handle for `a` twice and delays the last call without demanding any member. |
| [Evaluation](../crates/arcana/docs/evaluation.md) | The first two members share an Arcanum and the last gets a distinct identity, even if observed first. |

The [parser](../crates/arcana-parser/docs/parsing.md) preserves grouping
and source spelling.
[Static analysis](../crates/arcana-semantics/docs/analysis.md) checks the
whole tree and selects the nearest declaration of each normalized name.
Bound IR gives static consumers a checked tree with a source range for each
use, including expressions that will never run.
Its structural children form a finite tree.
Following a binding back to its definition can form a cycle, as in
`x where { x = x }`.

[Lowering](../crates/arcana-computation/docs/lowering.md) decides when to
demand a value, forward a handle or delay a computation.
The evaluator and the CLI read the same operand decisions from Computation IR.
The [work budget](../crates/arcana/src/machine/budget.rs) uses operand
counts and capture totals derived from that code.
Capture plans describe the free locals of the emitted code.
The [heap](../crates/arcana/docs/collection.md#environments) maps these
locals to cells for each execution and shares storage across environments.
All three representations share the source buffer.
The runtime can drop the syntax tree and Bound IR after lowering.

For example, `if true then 42 else <./missing.arc>` contains a file
reference in Bound IR.
After [branch selection](../crates/arcana-computation/docs/lowering.md#traversal),
only the integer operation remains in Computation IR.
Use Bound IR to enumerate all references in a checked unit.
Neither static analysis nor lowering opens the target.

## Execution and observation

Each `Handle` identifies a computation in one evaluation.
Observing it returns a `View` of the outer value or reports a failure.
The consumer chooses which member handles to observe and in what order.
For `{ answer: 42, other: x } where { x = x }`, observing `other` fails.
The retained handle for `answer` still yields `42`.

Within a demand, compiled code specifies which input to request first and
how to continue on success.
For `xs[i]`, the continuation identifies the code for `i`.
The [machine](../crates/arcana/docs/evaluation.md#control-and-updates)
checks the actual value of `xs` and holds that list in a frame while
evaluating the index.
A call in tail position returns to the frame already waiting for its
result, even across source units.

The control stack empties after each observation.
The heap preserves [shared results and failures](../reference/dynamic-semantics.md#demand-and-sharing)
across observations.
The machine caches results in the cells of individual computations.
Caching a call by its function's code and environment would merge the
two Arcanum constructions in the list example.
[Garbage collection](../crates/arcana/docs/collection.md) must keep every
handle exposed to the consumer valid, including after an interruption.

## Source units

When evaluation demands a source reference, the
[loader](../crates/arcana/docs/source-units.md) asks the
[resolver](../crates/arcana-resolver/README.md) for its target.
The resolver handles explicit file paths directly.
For `<world/earth.arc>` it asks a `Dependencies` provider for the normalized
name `world` in the referring unit's canonical base directory.

The [project library](../crates/arcana-project/README.md) implements this
interface using [local manifests](projects.md) and toolchain directories.
The CLI uses this provider for `arcana resolve` and `arcana test`.
Embedders can supply their own to `load_with` or `evaluate_with`.
The runtime has no production dependency on the manifest reader.

For a file, the canonical path determines both its identity and where
it resolves its own references.
The first demand loads and checks the target.
[Different routes to the same file](../examples/dependencies/README.md)
share a compiled unit and its root computation, including any failure.
For a [native unit](projects.md#native-units-in-core), the interpreter
returns a function directly.
Both kinds of function use the same argument sharing and arity checks.

## Toolchain libraries and consumers

The [core library](../library/core/README.md) supplies value inspection,
explicit errors and operations on functions, collections, numbers and text.
It combines native functions with Arcana definitions.
The [standard library](../library/std/README.md) uses only public core
operations to express traversal policies in Arcana.
In [Grey Sound Rescue](../examples/world/README.md), `std.references.collect`
reports both paths to Mei in the station's payload.
A graph search with `std.graph.reachable` visits her identity once.

The [test library](../library/test/main.arc) constructs ordinary Arcanums
with deferred Boolean checks.
The [runner](../crates/arcana-test/README.md) interprets these values
according to the [suite protocol](test-suites.md#case-protocol).
It walks the selected groups in field order and detects back edges using
collection keys on the current path.
Only after the runner returns does the CLI request optional details
about failed checks.
These observations share a work budget per failure.
An interruption leaves unfinished computations retryable.

## Source locations and failures

Each source range refers to the original bytes of one input.
A delayed handle retains its expression's origin even when lowering selects
a different operation to execute.
A closure runs in its defining unit, while a deferred argument keeps the
caller's unit and environment.
A test case can therefore originate in one file and fail in another.

A [diagnostic](../crates/arcana-diagnostics/README.md) and its attached
notes use the same input.
A runtime error retains its cause and a
[demand path](../crates/arcana/docs/evaluation.md#failure-context) that
can cross inputs and omit intermediate tail calls.
Two references to a missing file can share an I/O failure while reporting
their own reference locations.

The [source library](../crates/arcana-source/README.md) maps byte ranges
to line and column positions.
The [CLI renderer](../crates/arcana-cli/README.md#terminal-output) selects
a bounded excerpt and handles color, display widths and highlighting.
Diagnostic labels escape control characters in paths.
File lookup and successful `arcana resolve` output preserve line breaks.

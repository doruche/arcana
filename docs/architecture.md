# Toolchain architecture

The [CLI](../crates/arcana-cli/README.md) and
[Rust library](../crates/arcana/README.md) share a frontend.
Each run of the frontend handles one complete source unit.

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
Token inspection observes the parser as it runs, so even token output
depends on the syntactic context.
`check` and `inspect bound` stop after successful static analysis.
`inspect computation` also lowers the checked unit.
The library retains the compiled entry and creates a handle to its deferred
root computation.
Only observation starts evaluation.
[What the evaluator needs from compiled code](evaluation-boundaries.md)
compares this pipeline with two alternatives that each omit one of the IRs
from the execution path.

## Representations and passes

Representations shared by several consumers have their own crates.
Each defines its read interface, construction API and structural invariants.
A pass keeps its temporary tables private and must preserve any guarantees
that the construction API cannot check.

The [syntax tree](../crates/arcana-syntax/README.md) preserves grouping,
source order and original spellings, including names that may later fail
static checks.
The [parser](../crates/arcana-parser/docs/parsing.md) builds that tree.
Syntax inspection and static analysis can both read it without depending
on the parser's internal state.

### Bound IR

[Static analysis](../crates/arcana-semantics/docs/analysis.md) resolves names
and checks the entire tree before producing a
[Bound IR unit](../crates/arcana-bound/README.md).
This representation preserves expression structure and replaces lexical
name lookups with binding IDs.

In `x where { x = x }` the two uses of `x` occupy distinct positions in
a finite tree.
Both identify the same binding.
Following that binding to its definition value can lead back to the same
use indefinitely.

The builder checks structural ownership and that references stay within
the scope of their declarations.
The name resolver must select the nearest declaration with the same
normalized name.
A traversal of structural children always terminates.
A consumer that follows lexical links also needs to account for recursion.

### Computation IR

[Lowering](../crates/arcana-computation/docs/lowering.md) turns a bound unit
into [code for one unit](../crates/arcana-computation/README.md).
The compiler emits the decisions to demand a value, forward a handle or
delay a computation.
Before computing inputs, debug builds and crate unit tests
[check](../crates/arcana-computation/src/check.rs) the code tree,
lexical scope, declaration order and source ranges.
An [analysis of the emitted code](../crates/arcana-computation/src/inputs.rs)
derives which lexical bindings to save.
The AST and both IRs share the original source buffer.
After lowering, the evaluator can drop the AST and the bound tables.

One static `CodeEntry` can run in many environments.
Each `CapturePlan` describes which locals to keep at one boundary.
A template tells the evaluator which code to run when a cell is demanded.
Its origin identifies the source expression that produced the handle.
The operation it runs has its own source site for diagnostics.
An integer or source reference carries the exact range of text to read.
These distinctions let an operation change without moving the origin of
a deferred result or changing the spelling of a literal.

Consider `f(x) where { f = |v| [v, arcanum v], x = 1 / 0 }`.

1. `LetRec` introduces the two shared computations for `f` and `x`.
2. `Eval` requests the value of `f`, saving the handle for `x` until the
   call can proceed.
3. `Apply` passes that handle to the parameter `v`.
4. The list reuses the handle for the first element and delays a fresh
   Arcanum construction for the second.

The code specifies a local order wherever execution depends on an earlier
result.
The positions of code entries in the table impose no order on independent
demands.
A consumer can observe the second element as an Arcanum without triggering
the division.
Demanding its payload and demanding the first element both reach the same
failure.

The runtime decides the outcome of a demand and owns sharing, cancellation,
failure paths and garbage collection.
A [static continuation](../crates/arcana-computation/src/lib.rs) describes
how to use the first result of an operation.
A [machine frame](../crates/arcana/src/machine.rs) carries any values or
handles that must stay alive while waiting.
Each frame represents work to finish once a result arrives.
Calling a closure in a different unit changes where its body runs and
can add a diagnostic location to the waiting frame.
It requires no additional return step.
This boundary leaves the physical encoding of code open.
[Inputs to a computation](computation-inputs.md) examines how a call
transfers handles and which choices the interpreter can make about storage.

## Source units

The AST and Bound IR preserve the range and exact contents of every
source reference.
Use Bound IR to enumerate all references in a checked unit.
Computation IR retains those ranges for the `Load` operations it emits.
For example, `if true then 42 else <./missing.arc>` contains a reference
in Bound IR.
After [branch selection](../crates/arcana-computation/docs/lowering.md#traversal),
only the integer operation remains in Computation IR.
The frontend can check the referring unit without opening the target.
An unused reference can name a missing or invalid file.

When a reference is demanded, the
[loader](../crates/arcana/docs/source-units.md) asks the
[resolver](../crates/arcana-resolver/README.md) for a target unit.
The resolver handles file paths directly.
It consults a `Dependencies` provider for references like
`<world/earth.arc>`.
The provider receives the referring unit's canonical base directory and
the normalized dependency name.

The [project library](../crates/arcana-project/README.md) implements this
interface using [local manifests](projects.md) and toolchain directories.
The CLI combines this provider with the resolver for `arcana resolve`.
Embedders can use this provider or supply their own.
Use `arcana::load_with` for a file entry or `arcana::evaluate_with` to pair
in-memory text with an explicit base directory.
The runtime has no production dependency on the manifest reader.

The provider binds a name to a directory or to the runtime's fixed set
of [native units](projects.md#native-units-in-core).
For a native target the interpreter returns a function directly.
Both IRs use ordinary references and applications for native calls.
The interpreter checks arity and shares arguments for both kinds of
function.

For a file the canonical path determines both the unit's identity and where
it resolves its own references.
The first request runs the shared frontend on the target.
Other routes to that file reuse its compiled unit and the same root
computation, including a failure.
The [example application](../examples/dependencies/app/main.arc) compares
two references that reach one Arcanum through different projects.

Expression, binding, code, site and local IDs all belong to one unit.
An evaluation can span several units, each with its own source and origin.
A closure retains its definition environment while a deferred argument
retains the caller's environment and unit.
[Source unit rules](../reference/source-units.md)

## Execution and observation

Arcana source composes computations and invokes functions.
The consumer chooses which existing handles to observe.
An `arcana::Handle` identifies one computation in one evaluation.
Observing it returns a `View` of the outer value or reports a failure.
Each observation runs an [interpreter](../crates/arcana/docs/evaluation.md)
over Computation IR with an empty control stack.
The evaluation shares a heap across observations.
Its [collector](../crates/arcana/docs/collection.md) preserves completed
values and failures for reachable computations, including every handle
obtained by a consumer.

Consider a consumer reading `{ answer: 42, other: x } where { x = x }`.
Observing the root yields a record with both field handles.
Demanding `other` fails, and the retained handle for `answer` still yields
`42`.

Transformations of either IR must preserve this
[sharing behavior](../reference/dynamic-semantics.md#demand-and-sharing).
For example, two calls to `|| arcanum 1` can share the function but must
produce distinct identities.
Reusing the call result would merge those identities.
Duplicating a shared record can also change the identity of an Arcanum
constructed in one of its deferred fields.

## Toolchain libraries

The [core library](../library/core/README.md) exports functions in a record.
Its native units supply outer kind inspection, explicit errors, list shapes,
record access and construction, and string operations on Unicode scalars.
The rest of the library uses Arcana, including exact fraction decomposition,
list folds and substring search.
Only the public modules are needed to implement
[the standard library](../library/std/README.md).

Consider the two ways of traversing a model in
[Grey Sound Rescue](../examples/world/README.md).
`std.references.collect` preserves each occurrence of a link in its payload.
`std.graph.reachable` follows a caller-supplied relation and visits each
Arcanum identity once.
Both policies are expressible in Arcana, as are a depth bound for recursive
collections and a fold that can skip unread fields.
The runtime provides no graph traversal policy or Arcana operation for
observing collection identity.

## Test consumer

The [test library](../library/test/main.arc) uses ordinary Arcana functions
to construct cases with deferred Boolean checks.
The [suite protocol](test-suites.md#case-protocol) assigns meaning to
records, Arcanums and fields in this particular consumer.
The language and runtime have no test-specific operations.

The CLI selects one file and supplies a project environment to
`arcana::load_with`.
The [runner](../crates/arcana-test/README.md) accepts an existing
`Evaluation` and a selection.
It visits fields in declaration order and uses collection keys to detect
back edges along the current path.
It returns a report with the source origin of each visited case or problem.
The origin identifies the deferred computation, which can be a shared
binding or a call site in a suite.
The cause of a runtime error can belong to a different file.

Only after the runner returns does the CLI request optional information
about failed checks.
These extra observations share a work budget per failure.
[Interrupted demands](../crates/arcana/docs/evaluation.md#control-and-updates)
leave pending cells retryable, preserving other observations.

## Source locations and failures

Every source range refers to the original bytes of one input.
The [source library](../crates/arcana-source/README.md) maps those ranges
to line and column positions.
A [diagnostic](../crates/arcana-diagnostics/README.md) and its attached
notes use that same input.
The CLI pairs these diagnostics with the input name and available text.
Its [terminal renderer](../crates/arcana-cli/README.md#terminal-output)
uses the source line index to select a bounded excerpt around the error.
Color, display widths and source highlighting stay in the CLI.
Library callers can use the structured locations or the compact text display.

Library errors retain the original cause and any available source text.
A `FileError` keeps the path spelling and the original I/O error together
across project creation, lookup and loading.
Diagnostic labels escape control characters in paths.
File lookup and successful `arcana resolve` output preserve line breaks.
A [demand path](../crates/arcana/docs/evaluation.md#failure-context)
can span multiple inputs and omit intermediate tail calls.
Two references to a missing file can share the I/O failure while reporting
their own reference locations.

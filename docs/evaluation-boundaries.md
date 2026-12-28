# What the evaluator needs from compiled code

In [Grey Sound Rescue](../examples/world/main.arc), a reader can reach Mei
through the station roster and later through the coordinator field.
Both paths must reach the same Arcanum.
The reader can follow her station link back and leave the docks unread.
When the reader does visit the docks, two calls to the same constructor
must give different identities.

These observations justify two kinds of persistent state.
The compiled unit describes how to start work for any visit to the code.
An evaluation remembers the particular computations and results shared
across visits.
Only the work pending in the current observation needs a control stack.
The [toolchain](architecture.md) implements this design with two IRs and
an explicit machine.
The revised implementation keeps both interfaces and the demand and
update protocol.
It separates the source of a handle from the operation that produces its
value, then derives capture plans from the executable code.
The alternatives below were tested in separate copies of the runtime.

## Which information belongs together?

Consider an expression that puts a shared result and a call in one list.

```arcana
[a, a, make()] where { a = make(), make = || arcanum 0 }
```

| Question | Evidence in this example |
| --- | --- |
| Which declaration does each occurrence name? | Bound IR gives each use of `a` its own range and links both to one declaration. |
| How does each member get a handle? | Computation IR forwards `a` twice and delays the last call. Building the list demands none of them. |
| What needs an update? | The definition of `a` and the delayed call have independent cells. Entering the body of `make` needs no additional cell. |
| Which results are identical? | The first two members share one Arcanum. The last receives a fresh identity even though the body and captured environment are the same. |

The consumer can ask for the last member first.
The [language](../reference/dynamic-semantics.md#demand-and-sharing)
does impose order within a demand.
For example, `false + (1 / 0)` must fail the number check before the
division, and `false and (1 / 0)` must return `false`.
A sequence of instructions for one demand can respect both rules.
No global order of visiting the list follows from that sequence.

In the [machine](../crates/arcana/docs/evaluation.md#control-and-updates),
`Eval` enters code with an environment, `Demand` asks for an existing
handle, and `Return` supplies one outer value to the waiting operation.
Direct entry requires a unit, a code ID and an environment.
Only a demand that starts a suspended cell creates an update obligation.
Keeping these roles separate lets calls enter a body directly and lets
recursive definitions detect re-entry into an unfinished cell.

## Can either IR be omitted?

Two experimental interpreters removed opposite stages from the execution
path while retaining the same observation API.

**Emit code directly from a checked syntax tree.**
One compiler kept an occurrence-to-declaration map and borrowed the AST.
It still checked the entire unit before emitting any code.
On 3,041 valid units it produced the same instructions, source ranges and
capture plans as the compiler that constructs Bound IR.
Six invalid inputs also gave the same diagnostics.
The emitter had to handle grouping and name normalization and to agree
with the resolver on declaration order.

An owned [Bound IR](../crates/arcana-bound/README.md) gives static consumers
a checked tree independent of parser storage.
For example, `|x| [ x,x ]` and `|x| [x , x]` give identical computation
instructions, including the range of the list.
Bound IR still distinguishes the positions of the two references.
The [builder](../crates/arcana-bound/src/builder.rs) also accepts producers
whose allocation order differs from the lexical order.
These are reasons to keep the lexical interface.
Whether an execution-only path should materialize the tree is a separate
choice.

**Interpret Bound IR with capture information.**
A second interpreter used the expression dispatch from `cd66d40` with
the environment storage used at `dd1b166`.
It attached free locals, inputs to save and capture counts to the checked
tree.
In the [loop passing a previous list](open-questions.md#what-should-an-environment-retain)
the original interpreter retained 150,005 heap slots after collection.
Both the annotated tree and Computation IR retained five.
The deferred member yielded `2` in all three runs.
Exact capture can deliver this improvement in either representation.

The annotated interpreter had to recognize bare references when preparing
operands, inspect a call again when its callee returned, and pair a lambda
expression with its parameters at application.
Its budget estimates also had to agree with which operands were forwarded.
[Computation IR](../crates/arcana-computation/README.md) makes these
decisions available to the evaluator, the CLI and independent checks
through one interface.
For example, the evaluator can read `Reuse` or `Delay` without deciding
again whether a source expression qualifies for forwarding.
This is the main reason to keep the computation layer.

## Where should static control stop?

For `xs[i]`, the compiler can identify the first input, the locals needed
while waiting and the code for the index.
Once the list arrives, the [machine](../crates/arcana/src/machine.rs) can
check its kind and save that particular list while evaluating `i`.
It can then ask for one element without allocating an intermediate cell.

One prototype encoded a check on the first result, a second demand and a
final operation separately for indexing, Boolean operators, arithmetic,
ordering and equality.
The generic second frame still needed the actual first result.
It had to check that the saved value matched the final operation.
The current `Index` frame can only carry a list, and an arithmetic frame
can only carry a number.
The typed frames express this invariant directly.
Equality also needs a cursor over the particular collections encountered.
Its next demand can depend on an arbitrary number of earlier comparisons.

Another prototype put function definitions and continuations in two
tables in the compiled unit.
Closures and waiting frames carried indices.
Sharing just the parameters and body as one immutable function definition
gave the same sizes for the main runtime types on the test build.

| Representation | `Function` | `Cell` | `Frame` |
| --- | ---: | ---: | ---: |
| First Computation IR interpreter | 56 | 72 | 72 |
| Generic second frame | 56 | 72 | 80 |
| Two tables | 40 | 64 | 72 |
| Shared function definition | 40 | 64 | 72 |

These are inline sizes in bytes on arm64 macOS with Rust 1.99.1.
They exclude separate allocations.
In seven interleaved release runs on the same machine, the median peak
RSS of [`fold 100000`](testing.md#runtime-measurements) was 109.98 MiB
for the first interpreter, 106.97 MiB with two tables and 106.89 MiB
with a shared definition.
Median observation times were 213, 206 and 208 ms respectively.
For `any 100000` the two alternatives both increased peak RSS by about
1 MiB.
The [implementation](../crates/arcana/src/value.rs) now uses a shared
function definition and retains the existing continuation dispatch.
Keep the existing control machine until a concrete transformation or
another consumer needs a more explicit sequence.

## What must outlive a code rewrite?

A rewrite must distinguish the source of a deferred computation from
the operation it enters.
In the first interpreter (`e5a9316`), the unit table used one code ID for both.
Consider eliminating a conditional whose test is a literal Boolean.

```arcana
[x, if true then x else null, if true then 1 / 0 else null]
where { x = arcanum (if false then 0 else 007) }
```

- The first two handles have distinct origins and return the same identity.
  Replacing the conditional with a force before deciding whether to forward
  a reference can silently change the second handle's origin.
- The third handle originates at the conditional.
  Its division by zero points to the selected operation `1 / 0`.
- The payload originates at a conditional and returns `7`.
  The integer reader needs the digits `007`.
  Giving the selected instruction the range of the whole conditional
  would also change the input to the integer reader.

The [origin tests](../crates/arcana/tests/units/context.rs) distinguish
all three cases.
An experimental compiler retained a separate entry for the conditional
and transferred control to the selected child without creating another
cell.
A runtime experiment instead redirected execution on entry, keeping the
original site for the cell, re-entry errors and pending update.
Both approaches preserved these observations.
Both still checked names in the unused branch and left any file references
there unopened.
The [compiler](../crates/arcana-computation/docs/lowering.md#traversal) now
selects the arm during lowering, after checking both branches.
The template of a deferred conditional keeps the original site and names
the selected code directly.
This needs no extra instruction or cell and excludes reads in the unused
branch from enclosing capture plans.

There is another dependency even when the ranges stay exactly the same.
The first interpreter recognized a delayed call by matching an `Eval` with
an `Apply` continuation in the original instruction.
Combining an `Eval` and a first input of `Force` into a single request
passed all 215 Arcana cases but lost call notes in three Rust tests.
In a [model failure](../crates/arcana/tests/units/libraries.rs),
`read(100)` and `leg(0)` disappeared from the path to `core.require`.
Marking source calls during lowering restored the notes.
The [unit table](../crates/arcana/src/units.rs) now locates a source site
without inspecting an action.
The [machine](../crates/arcana/docs/evaluation.md#failure-context)
uses the origin of a suspended expression to identify a delayed call.
The runtime still decides when to add a note and how to avoid duplicates.

Repeating the combined request experiment on `314a201` preserved the
failure paths across 248 programs and 3,000 generated inputs.
Restoring the old instruction check in that experiment broke four Rust
tests.
Besides dropping the model calls, it added a note at a conditional whose
selected arm called a function in a different file.
The combined request remains an experiment.

Source ownership can also vary within one call.
In a [runner test](../crates/arcana-test/tests/runner.rs),
the entry supplies one argument, a second file supplies another and a third
file defines the callback used by a list generator.
Each file contains the same spelling `<./token.arc>` in a different directory.
The test drops the report and collects garbage before reading the retained
failure details.
The three references still reach distinct Arcanums in the same record.
The generated index keeps the source of the generation call.
A single current file for the entire call would lose them.

These examples also constrain the timing of a pass.
Building the [capture index](../crates/arcana-computation/docs/lowering.md#computing-free-locals)
while traversing Bound IR required the traversal to predict the uses in
the resulting actions.
The compiler now derives plans and counts from the emitted code.
Rebuilding the unit after changing a dependency updates the projections
of enclosing operations as well.
This requires the code to retain its tree of structural children and its
lexical scopes.
It does not establish that a rewrite preserves sharing, source locations
or demand order.

The extra traversal also removed the need to keep a map of pending
instructions while walking the source tree.
To compare lowering alone, we reused the checked units of 33 library,
test and example files and lowered the set 100 times per process.
The median time per set over five interleaved release runs fell from
0.42 ms at `69c6b27` to 0.20 ms at `314a201`.
This includes dropping the generated units.
The [observation measurements](open-questions.md#executing-computation-ir)
exclude lowering the entry unit and include loading and compiling any
dependencies demanded during execution.

## What must outlive an interrupted observation?

Three sets of references can differ during a single demand.

1. A continuation keeps what the rest of its operation can still use.
2. A reachable cell whose evaluation can be cancelled needs enough of its
   original task to start again.
3. A pending update needs a destination only while a reader can reach it.
   Its source information can still matter after the destination dies.

Consider `(|flag| [if flag then 42 else 0, [false]])(true)`.
Once the test is complete, the chosen branch needs no bindings.
Interrupting the first element can still require reading `flag` again.
In a deliberately broken collector, omitting the original task from
tracing let the sibling reuse the slot for `false`.
Retrying the first element then returned `0`.
The [regression test](../crates/arcana/tests/gc_semantics.rs) interrupts
at successive budgets, reads the sibling, collects and retries.
It also covers an addition that has already read its left operand.

This explains why a smaller continuation does not always release memory
immediately.
The [collector](../crates/arcana/docs/collection.md#tracing) must also
account for retries and handles reachable through published results.
An ordinary observation that can never be cancelled could have a different
retention policy.
That choice belongs to the observation protocol.

## How to judge another change

Compare sequences of public observations, including identities, origins,
failure paths and retries after an unrelated observation.
Also use returned functions in Arcana calls, since the Rust view reveals
only that a result is a function.
The [generated closure tests](testing.md#generated-cases) exercise these
observations against independent expectations on the current build.

For the annotated interpreter, alternative control and closure layouts,
and the combined request with source markings, the checks covered 248
programs in different traversal orders and 3,000 generated inputs.
The generated programs ran with collection disabled, collection before
every transition and interrupted attempts followed by retries.
The same checks compared sorted runs at `dd1b166` with persistent
environments at `18b8530`.
The two interpreters agreed on every recorded observation.
These checks can expose differences without requiring identical step
counts, stack depths or allocation totals.
They cannot establish equivalence for every program.

Keep [measurements](testing.md#runtime-measurements) for regressions
introduced by an implementation choice.
Even with exact capture, [merging environment arrays](computation-inputs.md#how-should-the-machine-carry-inputs)
could duplicate stable bindings when a single unused parameter was added.
The current trees share unchanged subtrees.
[Repeating an argument](computation-inputs.md#what-can-still-take-work)
can still change many leaves at once.
The [cost of graph traversal](open-questions.md#which-operations-would-help-model-traversal)
and the lifetime of generator sources have their own design questions.
Neither needs a solution to decide what information compiled code should
give the evaluator.

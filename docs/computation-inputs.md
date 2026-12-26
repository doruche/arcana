# Inputs to a computation

In [Grey Sound Rescue](../examples/world/main.arc), a reader can look up
Mei as the station coordinator, find her again in the roster and follow
her station link back to the starting point.
The reader can do all this before visiting any dock.
The two references to Mei must agree on her identity.
Each call to `dock` runs the same code and creates a fresh identity.

These observations give us a way to judge the
[boundary between the two IRs](architecture.md#representations-and-passes).
Bound IR identifies the declarations reached by each reference.
Computation IR specifies when to request a result and which references
to forward or computations to delay.
The evaluator supplies the cells for this particular visit to the code.
This division lets us change the storage for those cells independently
of the rules for sharing a result.

## What crosses the boundary?

Consider this call from [`foldl`](../library/core/list.arc).

```arcana
f(go(i - 1), xs[i - 1])
```

| Point in the call | Inputs carried forward |
| --- | --- |
| Waiting for `f` | The continuation saves `go`, `i` and `xs`. |
| Preparing the first argument | A new suspension receives `go` and `i`. |
| Preparing the second argument | Another suspension receives `xs` and the same `i`. |
| Entering a closure | The two parameters receive the caller's argument cells in order alongside the closure's own inputs. |

The two argument suspensions are created only after checking the callee
and arity.
The callee can ignore the first argument, even if asking for it would fail.
The three sets in the table describe which handles must be available.
An implementation can satisfy them without building three separate arrays.

A [`Template`](../crates/arcana-computation/src/lib.rs) gives a deferred
computation its origin, entry code and the locals to carry from the
current environment.
The enclosing operation supplies the rest of the contract.

- A delayed operand gets a fresh cell on each execution.
  A forwarded operand keeps its cell and its source origin.
- A function captures its outer locals at construction.
  Its parameters arrive at application, possibly from another unit.
- A recursive group reserves every definition's cell before preparing
  any right-hand side, including an alias.
  The body runs directly with its own selection from the extended scope.

An [update](../crates/arcana/docs/evaluation.md#control-and-updates) belongs
to the particular cell being evaluated.
Caching by code and inputs would make `f() == f()` true for
`f = || arcanum null`.
The [language requires distinct identities](../reference/dynamic-semantics.md#arcanums)
in this case.

## How much can the compiler know?

A [capture plan](../crates/arcana-computation/docs/lowering.md#computing-free-locals)
describes free references in the code we emit.
Consider a program that prepares a list and returns a function.
Comparing the list to itself first materializes all 50,000 elements.

```arcana
(|xs| if xs == xs then (|| 42) else null)(
    <core/list.arc>.generate(50000, |i| i)
)
```

Replace `|| 42` with each function below.
Observe the root function, call `Evaluation::collect_garbage` and read
`statistics().heap.total()`.

| Function | Captures | Result when called |
| --- | --- | --- |
| `\|\| 42` | None | `42` |
| `\|\| (42 where { dead = xs })` | `xs` | `42` |
| `\|\| (if true then 42 else xs)` | None | `42` |

The first and third functions each left 44 heap slots occupied.
The second kept 50,047 slots alive through a single input.
Before [literal branch selection](../crates/arcana-computation/docs/lowering.md#traversal),
the third function also retained 50,047 slots.
In this case changing which code is emitted removes an edge to the list.
Shrinking an environment entry would still leave that edge.

An experimental lowering pass followed references from the checked root.
It visited a `where` body immediately and visited a definition only on the
first reference to it.
This removed even mutually recursive groups with no incoming path.
The second function could then release the list.
That experiment alone kept both branches in the third example.

This experiment also changed the correspondence between source definitions
and emitted code.
Static checking still covers every definition.
An [independent capture check](../crates/arcana-computation/tests/captures.rs)
would need to account for omitted definitions when matching declarations
and reads by source range.
All 216 definitions in the 33 library, test and example files examined
were reachable by this criterion.
The compiler keeps every definition of each group it emits.

## How should the machine carry inputs?

The [current environment](../crates/arcana/docs/collection.md#environments)
maps local IDs to cell IDs.
Two experimental interpreters assigned positions in declaration order,
adjusting every read after selecting a subset of inputs.
One stored a single array of cells per environment.
The other kept each group of declarations separate and shared equal wide
arrays.
Both used the same demand and update rules.
Three examples show why the representation is still open.

**Ordering.**
In `|x,y| || [y,x]` the list places the inputs in reverse declaration order.
Building the list demands neither input.
An implementation using positions can reuse the entire input only if
the reader and writer agree on the layout.
In `(|x,y| [x,y])(a,a)` two positions can refer to one cell.

**Compiled size.**
In `|a,b,c,d| a + (b + (c + d))` successive continuations save three,
two and one input.
Listing every position takes N(N−1)/2 entries for N parameters, even
if the function is never called.
The positional prototypes stored 8,386,560 indices for 4,096 parameters.
Each selection here fits in one contiguous range.
The current [interval index](../crates/arcana-computation/docs/lowering.md#indexing-the-intervals)
uses linear space even for irregular selections.

**Retained storage.**
Consider following `next` repeatedly while leaving each `f` deferred.

```arcana
node(0) where {
    node = |i| { next: node(i + 1), f: || [i, a, b, c] },
    a = 1, b = 2, c = 3,
}
```

As the outer group grows, a flat array repeats many stable handles for each
new `i`.
Keeping captures separate from parameters permits sharing that group.
The current machine can lose this opportunity when enough unused parameters
cause it to merge the two groups.
To reproduce this, expand the three outer bindings to 2,048 and observe
2,048 records.
Give `node` extra unused parameters and pass the first outer binding for
each one, including on recursive calls.
Going from 2,046 to 2,047 extra parameters brought the total including
`i` to 2,048 and triggered the merge.
After collection, the net increase in outstanding allocation requests
went from 1.82 to 65.68 MiB on a 64-bit build.
This counts reserved capacity and excludes allocator overhead.
Keeping groups separate avoided the jump, but passing all the stable inputs
as parameters alongside `i` defeated sharing by whole group again.

## When can one argument copy every outer binding?

A unary callback can trigger the same loss of sharing.
Consider observing each Arcanum while leaving its payload deferred.

```arcana
<core/list.arc>.generate(512, |i| arcanum [i, x0, x1, x2, x3, x4, x5, x6])
where { x0 = 0 }
where { x1 = 1, x2 = 2 }
where { x3 = 3, x4 = 4, x5 = 5, x6 = 6 }
```

The [call](../crates/arcana/src/machine/call.rs) adds a fresh binding for
`i` to the same captured environment each time.
The [scope implementation](../crates/arcana/src/heap/scope.rs) merges it
with the run containing `x0`.
The resulting two bindings merge with the next two, then with the next
four, and so on.
The outer cells remain shared, but the fresh index makes each complete
array of bindings distinct.
Each payload needs all the bindings and keeps its array alive.
For N outer bindings and M observed elements, the arrays reachable from
the payloads can hold M × (N + 1) entries.
Sharing the outer runs would take N + M entries.

To reproduce the measurements, extend the example to `x4094`, doubling
the group size from 1 in the innermost group to 2,048 in the outermost.
Include every name in the payload.
Compare with a single group containing the same 4,095 definitions.

1. Observe the root list and its first element, then collect garbage.
2. Try the second element with three units of work.
   Retry without a limit and observe the remaining elements.
   Leave all payloads deferred.
3. Collect again and measure the net increase in bytes held by live
   allocations since the collection in step 1.

These release measurements on arm64 macOS sum the requested sizes of
live allocations in KiB, including reserved capacity and excluding
allocator overhead.
Peak process memory is a separate measurement.

| Interpreter | One group | Twelve groups |
| --- | ---: | ---: |
| Bound IR (`cd66d40`) | 96.98 | 96.51 |
| First Computation IR (`e5a9316`) | 120.32 | 32,832.32 |
| Revised Computation IR (`b57d2f7`) | 120.32 | 32,832.32 |

At `b57d2f7` allocation requests during the interrupted attempt alone
totaled 128 bytes with one group and 196,656 bytes with twelve.
These totals include allocations freed before the attempt returned.
The [work estimate](../crates/arcana/src/machine/budget.rs) omits the
cost of merging the closure's bindings for both ordinary calls and
generated elements.
The budget limits interpreter work and gives no hard memory bound.

For a smaller check, extend one environment of 255 bindings 64 times,
each time adding a fresh parameter to the original environment.
Compare a single group with eight groups of sizes 1, 2, 4, …, 128
from inner to outer.
Keep the results alive through collection and count entries in their
binding arrays once per distinct backing store.
At `b57d2f7` one group left 319 entries and eight groups left 16,384.

The [storage question](open-questions.md#how-can-calls-share-a-wide-closure-environment)
remains open.
Merging the outer runs at closure creation moved the copying to closures
that were never called.
Keeping every group separate could instead create one scope per group
per result when a projection omitted the outermost binding.
Separating only the newest argument lost sharing again with a local
`where { z = i }` and a payload that needed both `i` and `z`.

## What must survive a rewrite?

The [machine](../crates/arcana/src/machine.rs) keeps runtime values in
frames alongside the instructions for resuming a demand.
For example, an index operation waits for a list first.
Only after it gets one can it save that particular list while evaluating
the index.
Changing how code addresses its inputs can leave this rule intact.

A rewrite must also preserve the source of a delayed call for
[failure reporting](../crates/arcana/src/units.rs).
The compiler records this information at the template's origin.
The machine can then retain the [failure path](../crates/arcana/docs/evaluation.md#failure-context)
even if a rewrite changes the instructions implementing the call.
The [rewrite experiments](evaluation-boundaries.md#what-must-outlive-a-code-rewrite)
show how this affects a failing call in a model.

## Criteria for another representation

Keep the input requirements visible in Computation IR.
Try changes to addressing and storage independently in the interpreter.
In a run of the [workspace suite](testing.md#arcana-suites),
8,652 environment projections selected a proper subset of at least two
bindings.
Of those, 6,030 selected two or three and only one selected 16 or more.
This suggests a small experiment.
Precompute small selections with a bounded amount of space
per site and retain the interval plan for wide selections.
Check how much extra machinery this needs before adopting a second path.

- Preserve identity, origins and failure paths across units and retries.
  A reachable evaluation in progress needs its original inputs to restart,
  even if its current continuation needs fewer.
- If several selections share storage, trace every cell reachable through
  any of them.
  A single visit to the first selection can miss other live cells.
  The [overlapping capture test](../crates/arcana/tests/gc_semantics.rs)
  observes `[y,x]` and `[z,y]` after collection in reverse order.
- Measure preparation, observation and retained storage separately.
  Include deep scopes, wide and interleaved subsets, and incremental reads
  of a model alongside the [runtime workloads](testing.md#runtime-measurements).

For related treatments, Sestoft describes environment trimming and
reindexing in [*Deriving a lazy abstract machine*](https://doi.org/10.1017/S0956796897002712),
sections 4.3–4.4.
Peyton Jones distinguishes free variables, arguments and update behavior
in [the STG machine](https://www.microsoft.com/en-us/research/wp-content/uploads/1992/04/spineless-tagless-gmachine.pdf),
sections 3–4.

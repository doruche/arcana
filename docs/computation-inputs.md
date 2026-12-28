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

At `18b8530` the first and third functions each left 39 heap slots occupied.
The second kept 50,042 slots alive through a single input.
Before [literal branch selection](../crates/arcana-computation/docs/lowering.md#traversal),
the third function also retained the list.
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

The [runtime](../crates/arcana/docs/collection.md#environments) gives each
reader an immutable map from local IDs to cell IDs.
Extending a map preserves it for other readers.
Restricting it keeps each selected name paired with its original cell.
Binding arguments associates the prepared cells with the callee's
parameters in order, allowing renaming, reordering and repetition.

For example, in `f(a,a)` with `f = |x,y| || y`, the inner function needs
only `y`.
The caller supplies the same cell twice, and the closure keeps that cell
even though it drops `x`.
In `f(arcanum 0, arcanum 0)` the two arguments have separate cells.
The closure can release the first without demanding either.

Two experimental interpreters assigned positions in declaration order,
adjusting every read after selecting a subset of inputs.
One stored a single array of cells per environment.
The other kept each group of declarations separate and shared equal wide
arrays.
Both used the same demand and update rules.
Three examples show what to check when choosing a representation.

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
The earlier interpreter could lose this opportunity when enough unused
parameters caused it to merge the two groups.
To reproduce this, expand the three outer bindings to 2,048 and observe
2,048 records.
Give `node` extra unused parameters and pass the first outer binding for
each one, including on recursive calls.
Going from 2,046 to 2,047 extra parameters brought the total including
`i` to 2,048 and triggered the merge.
Keeping groups separate avoided the jump, but passing all the stable inputs
as parameters alongside `i` defeated sharing by whole group again.

These runs measure the change in live allocation sizes in MiB between
explicit collections before the first observation and after the last.
They include reserved capacity and exclude allocator overhead.
In the last row each call forwards all 2,048 stable arguments to the next.

| Inputs to `node` | Sorted runs (`dd1b166`) | Persistent trees (`18b8530`) |
| --- | ---: | ---: |
| `i` alone | 1.70 | 2.17 |
| `i` and 2,046 unused parameters | 1.69 | 2.42 |
| `i` and 2,047 unused parameters | 65.55 | 2.42 |
| `i` and 2,048 forwarded parameters | 65.52 | 5.98 |

## When can one argument copy every outer binding?

Even a unary callback could trigger the same loss of sharing.
Consider observing each Arcanum while leaving its payload deferred.

```arcana
<core/list.arc>.generate(512, |i| arcanum [i, x0, x1, x2, x3, x4, x5, x6])
where { x0 = 0 }
where { x1 = 1, x2 = 2 }
where { x3 = 3, x4 = 4, x5 = 5, x6 = 6 }
```

The [call](../crates/arcana/src/machine/call.rs) adds a fresh binding for
`i` to the same captured environment each time.
At `dd1b166` each call merged it with the run containing `x0`.
The resulting two bindings merged with the next two, then with the next
four, and so on.
The outer cells stayed shared, but the fresh index made each complete
array of bindings distinct.
Each payload needed all the bindings and kept its array alive.
Even if a sequence of extensions rarely incurred a long series of merges,
these calls all started from the same point in that sequence.
For N outer bindings and M observed elements, the arrays reachable from
the payloads can hold M × (N + 1) entries.
Sharing the outer runs would take N + M entries.

To reproduce the measurements, extend the example to `x4094`, doubling
the group size from 1 in the innermost group to 2,048 in the outermost.
Include every name in the payload.
Compare with a single group containing the same 4,095 definitions.

1. Observe the root list and collect garbage.
   Observe its first element and collect again.
2. Try the second element with three units of work.
   Retry without a limit and observe the remaining elements.
   Leave all payloads deferred.
3. Collect again and measure the net increase in bytes held by live
   allocations since the end of step 1.

These release measurements on arm64 macOS sum the requested sizes of
live allocations in KiB, including reserved capacity and excluding
allocator overhead.
Peak process memory is a separate measurement.

| Interpreter | One group | Twelve groups |
| --- | ---: | ---: |
| Bound IR (`cd66d40`) | 96.98 | 96.51 |
| First Computation IR (`e5a9316`) | 120.32 | 32,832.32 |
| Revised Computation IR (`b57d2f7`, `dd1b166`) | 120.32 | 32,832.32 |
| Persistent trees (`18b8530`) | 1,137.43 | 1,137.34 |

The [current implementation](../crates/arcana/src/heap/env.rs) splits
the ordered map by position, independently of declaration groups.
In this example the 4,095 outer bindings occupy 255 full leaves of 16
and a final leaf of 15.
Each call keeps the 255 full leaves, builds one new leaf containing the
index and rebuilds eight branches leading to it.
The result costs more than the previous single-group layout.
Both layouts now retain the same number of leaves and branches.

At `dd1b166` the interrupted attempt alone requested 128 bytes with one
group and 196,656 bytes with twelve.
The tree version requested 624 bytes in both cases.
These totals include allocations freed before the attempt returned.
For an ordinary call, replace the generator with
`(|f| [f(0), …, f(511)])(callback)`.
Use the same twelve groups and a callback that returns
`arcanum [i, x0, …, x4093]` for `i >= 0` and `arcanum [i, x4094]` otherwise.
Five work units reach the parameter binding.
The request total fell from 196,576 to 544 bytes.
The [budget](../crates/arcana/src/machine/budget.rs) still estimates
work from the operation, independently of which nodes the heap can reuse.

The [storage test](../crates/arcana/src/heap/env/tests.rs) extends one
environment of 255 bindings 64 times, each time adding a fresh parameter
to the original environment.
At `b57d2f7` one group left 319 entries and eight groups left 16,384.
Both ways of building the parent now produce the same root.
After dropping the parent the children share 15 full leaves and each
keeps one private leaf, for 1,264 entries in total.
Counting node requests also detects an implementation that rebuilds
the entire map and only then finds the shared parts.
The [call test](../crates/arcana/tests/collection.rs) bounds the number
of requests during ordinary and generated calls, interruption and retry.

## What can still take work?

The heap recognizes identical subtrees by their actual bindings.
This also works after parameter renaming or several successive selections.
A proper subset still requires looking up the selected cells and building
the ordered result.
In the twelve-group example, omit the last outer name from the payload
using the conditional callback above.
Net live growth was 1,186 KiB with trees, while the cumulative requests
from the second attempt up to the final collection reached 35,246 KiB.

With a fixed ordered set of names, changing one binding affects one
leaf and its ancestors.
A single argument can appear at many positions.
Consider forwarding `i` and 255 outer variables to a second function
which saves all 256 parameters in a deferred payload.
With 512 calls the trees retained about 832 KiB more after the first
element.
Replacing every other outer argument with `i` changed every leaf.
Growth then reached 4,784 KiB, compared with 2,270 KiB for the same
program at `dd1b166`.
Replacing the arguments reduced the number of live cells from 1,824
to 1,696.
The [remaining question](open-questions.md#which-bindings-could-share-more-storage)
is when further sharing justifies extra work and storage.

## What must survive a rewrite?

The [machine](../crates/arcana/src/machine.rs) keeps runtime values in
frames alongside the instructions for resuming a demand.
For example, an index operation waits for a list first.
Only after it gets one can it save that particular list while evaluating
the index.
Changing how code addresses its inputs can leave this rule intact.

A rewrite must also preserve the source of a delayed call for
[failure reporting](../crates/arcana/src/machine/context.rs).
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

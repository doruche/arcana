# Runtime and library questions

These questions come from running core and std on the interpreter.
The [language reference](../reference/README.md) describes observable
behavior and tracks [open language rules](../reference/open-questions.md)
separately.

## What stays live during a fold?

The [collector](../crates/arcana/docs/collection.md) can release the
previous activation of a tail call.
It cannot discard the work a caller still needs to do.
With 100,000 elements, summing with [`foldl`](../library/core/list.arc)
reached 400,007 pending frames.
An unsuccessful `any` search through `foldr` reached 200,009.
Both stacks grow with the input.

Forcing every accumulator would change which programs succeed.
For example, `list.foldl([1 / 0, 42], 1 / 0, |acc, x| x)` returns `42`.
The [demand tests](../library/core/tests/list.arc) cover this case.
An operation that promises a strict fold would need its own contract.

The stack can also retain spare capacity after the observation finishes.
At that point its frames have all been dropped.
Should a large one-off observation return part of this storage before the
next request?

## What should an environment retain?

Consider a loop which passes the previous list along but uses it only at
the last step.

```arcana
go(50000, null) where {
    go = |i, prev| if i == 0 then prev else go(i - 1, [i + k]),
    k = 1,
}
```

Observe the root list, leave its element deferred, call
`Evaluation::collect_garbage` and read `statistics().heap.total()`.
At `cd66d40` this retained 150,005 heap slots.
A suspended expression with two free names kept the whole scope, including
`prev`.
With [capture plans](../crates/arcana-computation/docs/lowering.md#computing-free-locals)
the same observation retained five slots.
The list element needs the cells for `i` and `k` and yields `2` on demand.
The [collection tests](../crates/arcana/tests/collection.rs) also check
closures, recursive bodies and waiting calls and branches.

An [indexed plan](../crates/arcana-computation/docs/lowering.md#indexing-the-intervals)
occupies constant space.
Producing an environment for a wide subset can still take substantial work.
For example, a record can defer a function capturing many outer locals
alongside a fresh parameter on each recursive call.
[Shared binding arrays](../crates/arcana/docs/collection.md#environments)
reduce retained storage, but selecting, sorting and comparing the bindings
still costs time on each call.
If both the number of calls and the number of required bindings grow,
the work can grow at least quadratically.
How often do model constructors repeatedly capture a wide subset of locals?
A different representation should be tested on sparse reads, interleaved
subsets and changing parameters as well as full captures.
[Inputs to a computation](computation-inputs.md) compares two experiments
with positional access and shows when changing the set of dependencies
itself can release a large graph.

## How can calls share a wide closure environment?

At `b57d2f7`, adding a single argument can copy every binding in the
closure into a new array on each call.
The [unary callback example](computation-inputs.md#when-can-one-argument-copy-every-outer-binding)
keeps 512 Arcanums alive without opening their payloads.
With 4,095 constants in one `where` group, retained storage grows by
about 120 KiB between the first and last observations.
Splitting the same constants across twelve nested groups raises that
growth to 32 MiB, with only 11 more scopes after collection.

How can the runtime share stable bindings across calls while keeping
lookup efficient in deep scopes?
An alternative also needs to handle a second extension in the function
body, closures that are never called and projections that omit a binding
from an outer scope.
Measure the storage of distinct arrays as well as the number of scopes,
including after collection and retry.
Check how much work a call can still do before exhausting a small
budget, both for ordinary calls and for generated elements.

## How long should generated elements live?

A reachable generator keeps its source even when its length is zero or
every element already has a result.
An interrupted first demand at a fresh index can also leave a suspended
cell in its index table.
Retrying that index reuses the cell.
Visiting many different indices with a tiny budget can therefore grow the
table without producing any values.
When could the generator release a source or discard an unfinished slot
while preserving completed results, failures, origins and re-entry checks?

The evaluation also keeps compiled units, lookup results and spare table
capacity.
If a future consumer can create independent computations or unload roots,
how will it keep [retained handles](../crates/arcana/docs/collection.md#roots-and-handles)
valid?

## Which operations would help model traversal?

[`graph.reachable`](../library/std/graph.arc) extends a predicate with
each newly discovered Arcanum.
Testing membership may compare an edge's target with every known identity.
For V nodes and E edges this can take O(V × E) identity comparisons,
quadratic on a ring and cubic on a complete graph.
Would an identity set or map serve other models as well?
Any design should preserve discovery order and leave the traversal policy
in Arcana.

There is a separate question about composing short-circuiting traversals.
Given `a = arcanum [b, 1 / 0]` and `b = arcanum null`, the following
queries differ in how they obtain the next neighbor.

| Query | Result |
| --- | --- |
| `refs.any(a, \|link\| link.target == b)` | `true` |
| `graph.has_path(a, \|node\| decipher node, b)` | `true` |
| `graph.has_path(a, refs.targets, b)` | Division by zero |

[`refs.targets`](../library/std/references.arc) maps over a concatenation
whose length depends on all the links in the payload.
Even requesting the first target requires discovering that shape.
Could a fold or a lazy sequence let the graph search ask for one neighbor
at a time while preserving the order of occurrences?

## What belongs in a native unit?

[`string.contains` and `split`](../library/core/string.arc) share a linear
substring search, but visiting a scalar materializes an exact Arcana number.
[`number.numerator` and `denominator`](../library/core/number.arc) recover
components with Euclid's algorithm on rationals.
The [Rust representation](../crates/arcana/src/number.rs) already stores
the reduced components.
Before introducing a primitive, measure a representative model and check
demand order, failure locations, Unicode scalar semantics and exactness
against the Arcana implementation.

## Measurements

These are medians of five fresh processes per configuration, run in
interleaved order on an Apple M5 with macOS 27.2.1 and Rust 1.99.1 in
release mode.
Each entry gives **peak RSS in MiB / observation time in ms**.
RSS covers the entire process (`/usr/bin/time -l`).
The [timed observation](testing.md#runtime-measurements) includes loading
demanded libraries and excludes parsing and checking the entry.

| Workload | Before (`5d1b61f`) | GC disabled (`a3c4517`) | Automatic (`a3c4517`) |
| --- | ---: | ---: | ---: |
| `tail 100000` | 44.5 / 55.4 | 24.2 / 44.1 | 3.2 / 43.6 |
| `fold 100000` | 155.5 / 185.1 | 112.7 / 146.5 | 86.0 / 159.0 |
| `any 100000` | 152.0 / 156.4 | 95.3 / 109.2 | 46.3 / 122.6 |
| `string 100000` | 104.6 / 142.2 | 70.4 / 100.6 | 28.8 / 109.1 |
| `merge 8000` | 37.1 / 96.3 | 28.9 / 11.4 | 26.6 / 14.3 |
| `ring 1000` | 118.7 / 132.3 | 26.8 / 68.7 | 8.6 / 78.6 |
| `clique 100` | 133.0 / 146.5 | 37.4 / 78.2 | 7.0 / 83.4 |
| `buffers 300` | unavailable | 79.4 / 11.4 | 4.7 / 7.0 |

The earlier revision predates indexing of wide records, changes to lexical
storage and garbage collection.
Compare the last two columns to isolate the cost and benefit of collecting.
For example, most of the improvement in merge time appears with GC disabled.
Each workload checked its answer and took the same number of interpreter
steps across the available configurations.
Timing and memory use depend on the platform and allocator.

### Executing Computation IR

All three revisions ran with automatic collection and the same Arcana
libraries, using the machine, toolchain and sampling method above.
The baseline at `cd66d40` interprets Bound IR directly.
The first Computation IR interpreter at `e5a9316` computes capture plans
while walking the checked tree.
The [revised compiler](../crates/arcana-computation/docs/lowering.md)
at `314a201` computes them from the emitted code.
Its runtime also shares static function definitions and separates source
sites from executable entries.
The timed observation includes compiling any files loaded on demand.
Each entry gives **peak RSS in MiB / observation time in ms**.

| Workload | Bound IR (`cd66d40`) | First Computation IR (`e5a9316`) | Revised (`314a201`) |
| --- | ---: | ---: | ---: |
| `tail 100000` | 3.23 / 44.14 | 3.39 / 54.27 | 3.33 / 50.81 |
| `fold 100000` | 86.02 / 156.87 | 109.94 / 212.41 | 107.05 / 203.50 |
| `any 100000` | 46.28 / 121.25 | 47.22 / 176.85 | 48.42 / 166.03 |
| `string 100000` | 28.84 / 107.60 | 35.14 / 168.29 | 34.70 / 155.52 |
| `merge 8000` | 26.53 / 14.27 | 26.58 / 19.28 | 27.45 / 18.65 |
| `ring 1000` | 8.64 / 77.43 | 7.55 / 134.59 | 7.80 / 125.46 |
| `clique 100` | 7.11 / 80.70 | 7.64 / 154.07 | 7.73 / 143.49 |
| `stack 160000` | 31.09 / 111.03 | 31.67 / 125.08 | 31.88 / 121.56 |
| `join 160000` | 27.91 / 324.90 | 25.19 / 430.35 | 25.77 / 418.17 |
| `buffers 300` | 4.73 / 6.92 | 4.91 / 7.14 | 5.00 / 7.06 |

All ten workloads checked their answers and took the same number of
machine steps across the three revisions.
The revised interpreter still took about 1.3 times as long as the Bound IR
interpreter for `fold` and 1.8 times as long for `clique`.
The two Computation IR versions allocated the same number of scopes in
each workload.
For `fold` both allocated 600,024 scopes, compared with 300,006 in the
Bound IR interpreter.

The [retention example](#what-should-an-environment-retain) measures live
heap slots after collection.
Peak process memory also covers code, the pending stack, temporary objects
and backing storage.
Relative to the first Computation IR version, peak RSS fell by about
3 MiB for `fold` and rose by about 1 MiB for `any`.
These measurements cover the entire change, including environment storage.
They do not isolate the cost of any single part of the interpreter.

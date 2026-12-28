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
and an unsuccessful `any` search through `foldr` each reached 200,006
pending frames in the [runtime workloads](testing.md#runtime-measurements).
At `4495c5d` these counts were 400,007 and 200,009 respectively.
Attaching [failure context](#cross-unit-tail-calls) to existing frames
removed the extra returns across files.
Both stacks still grow with the input.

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
[Shared subtrees](../crates/arcana/docs/collection.md#environments)
can reduce retained storage, but selecting, sorting and comparing bindings
still costs time on each call.
If both the number of calls and the number of required bindings grow,
the work can grow at least quadratically.
How often do model constructors repeatedly capture a wide subset of locals?
A different representation should be tested on sparse reads, interleaved
subsets and changing parameters as well as full captures.
[Inputs to a computation](computation-inputs.md) compares two experiments
with positional access and shows when changing the set of dependencies
itself can release a large graph.

## Which bindings could share more storage?

At `dd1b166`, adding a single argument could copy every binding in the
closure into a new array on each call.
The [unary callback example](computation-inputs.md#when-can-one-argument-copy-every-outer-binding)
used about 120 KiB of additional storage with one group of definitions
and 32 MiB with twelve groups.
The current interpreter rebuilds at most one partial leaf and a path of
branches when adding that argument.
Both layouts used about 1.1 MiB.

A few alternatives help explain the choice.
Merging at closure creation moved the copying to closures that were
never called.
Keeping every group separate could create one scope per group per result
when a projection omitted one outer binding.
Separating only the newest argument lost sharing again with a local
`where { z = i }` and a payload that needed both `i` and `z`.

When a call [repeats a changing argument](computation-inputs.md#what-can-still-take-work),
every leaf can change at once.
Would encoding repeated arguments once help in ordinary models?
A selection might keep just the last occurrence of the argument.
It still needs to find the right cell after other bindings and the
parent map are collected.
Compare preparation work, live storage and the
[cost on smaller environments](#persistent-environments) together.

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

### Persistent environments

These runs compare the previous interpreter with
[shared binding trees](../crates/arcana/docs/collection.md#environments)
using automatic collection and the same sampling method as above.
Each entry gives **peak RSS in MiB / observation time in ms**.

| Workload | Sorted runs (`dd1b166`) | Persistent trees (`18b8530`) |
| --- | ---: | ---: |
| `tail 100000` | 3.31 / 51.37 | 3.80 / 58.63 |
| `fold 100000` | 107.06 / 220.30 | 122.31 / 293.82 |
| `any 100000` | 48.44 / 184.75 | 54.23 / 256.38 |
| `string 100000` | 34.47 / 181.38 | 41.34 / 245.38 |
| `merge 8000` | 27.42 / 20.31 | 29.78 / 25.14 |
| `ring 1000` | 7.77 / 146.61 | 9.09 / 227.47 |
| `clique 100` | 7.59 / 160.64 | 8.41 / 240.68 |
| `stack 160000` | 31.78 / 130.03 | 33.41 / 148.71 |
| `join 160000` | 25.69 / 469.99 | 26.34 / 548.38 |
| `buffers 300` | 4.92 / 7.94 | 5.05 / 8.10 |

Each workload agreed on the answer, interpreter steps, peak stack depth
and numbers of cells and generators allocated.
Sharing by actual bindings requires looking up even small leaves in an
index, and the collector also has to prune that index.
The timing includes all changes to evaluation and collection.
For example, the median observation of `ring` took about 55% longer.
The [wide closure measurements](computation-inputs.md#when-can-one-argument-copy-every-outer-binding)
separately count storage retained across many observations.

### Cross-unit tail calls

Consider two files, `even` and `odd`.
In `even` the expression is `|n| if n == 0 then true else <./odd>(n - 1)`.
In `odd` the same function calls `<./even>`.
Observe the root of `<./even>(100000)` with an in-memory entry in that
directory.
For the failure case, replace `true` with `1 / 0` in both files.

At `4495c5d` every call across files left a diagnostic frame to pop.
At `cd009bc` the [waiting operation](../crates/arcana/docs/evaluation.md#failure-context)
keeps just the first and last such calls on the way to its result.
The failure retained two call locations instead of 100,001.
Doubling the successful run to 200,000 calls still needed five frames.
The [regression tests](../crates/arcana/tests/units/context.rs) also
compare steps and budget costs after loading both functions.

| Workload | Peak frames before / after | Peak RSS in MiB before / after | Observation in ms before / after |
| --- | ---: | ---: | ---: |
| 100,000 calls, success | 100,008 / 5 | 12.64 / 2.91 | 74.41 / 74.33 |
| 100,000 calls, failure | 100,008 / 5 | 24.98 / 2.91 | 75.86 / 73.46 |
| `stack 160000` | 160,006 / 160,006 | 33.06 / 34.02 | 134.70 / 138.19 |

These are interleaved release runs on an Apple M5 with macOS 27.3.1,
Rust 1.99.1 and automatic collection.
The medians cover nine fresh processes per revision for each tail call
case and seven for the [pending additions](testing.md#runtime-measurements).
RSS covers the whole process.
Observation time excludes formatting the error.

The main saving was space on long tail calls.
Each frame now carries an optional pointer to context allocated on demand,
increasing its inline size from 72 to 80 bytes on this build.
The additions in `stack` still need a frame each and used more memory.

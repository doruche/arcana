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

For longer sessions, a reachable generator keeps every materialized index,
and a closure using several bindings can retain an entire scope chain.
The evaluation also keeps checked units, lookup results and spare table
and stack capacity.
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

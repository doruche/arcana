# Garbage collection

The [evaluator](evaluation.md) uses a precise, non-moving mark-and-sweep
[collector](../src/heap/collect.rs).
One evaluation owns three tables of objects with stable slot numbers.
Slots holding unreachable objects may be reused.
Arcanum identities and collection IDs use separate, monotonically increasing
serial numbers.
Neither kind of identity can be recycled by a sweep.

## Roots and handles

Every loaded unit keeps one root, even if the only current path back to
that unit is a source reference in code.
An active observation adds its next control action and all pending frames.
The machine can pause between complete transitions.
Allocation itself never collects, so temporaries in Rust locals need no
registration within a transition.

A consumer can copy a `Value` and drop the view that supplied it.
This works without external root registration because of three invariants.

1. The first handle is the permanent entry root.
2. A successful observation commits the result to the demanded cell before
   exposing a view.
   A ready result is immutable.
   Its members and payload remain reachable whenever the cell is reachable.
3. A generated handle refers to a descriptor and an index.
   A reachable list keeps its descriptors and all materialized indices.
   Reading a handle for a previously unseen index allocates no cell.

Consequently every handle a consumer could retain stays reachable,
including after the last transition of an observation.
Failure and interruption can only update unfinished cells.
They cannot remove an edge from a published result.
An API that returns independent computations or removes roots would have
to revisit this argument before exposing handles.

## Tracing

The [heap](../src/heap.rs) follows references with a worklist.
Each object is marked before enqueueing, so cycles need no special handling.
Rust owns buffers and code, but containers of handles still need tracing.

| Object | References |
| --- | --- |
| Suspended or evaluating cell | Original lexical environment or generator function, also needed on cancellation |
| Ready cell | Closure environment, Arcanum payload or collection members in the result |
| Scope | Older run of bindings and cells in this run |
| Generator | Function or source record and all materialized cells |
| Control and frames | Environments, values, partial native results and comparison cursors |

A pending update is a weak reference.
Its only use is to write back a result or cancel the computation.
Any possible reader, including a recursive demand or a retry through a
reachable task, keeps the cell alive independently.
After marking, disconnect updates to unreachable cells before reclaiming
their slots.
The frames keep their source sites and still take the same return steps.
Thus a chain of delayed calls can retain many frames while allowing their
argument cells and environments to be collected.

A cached error retains its own source locations and has no heap references.
Comparison history stores serial numbers.
The [comparison cursors](../src/machine/equality.rs) still need the actual
members they may visit.
A [native scan](../src/machine/native.rs) retains its input and partial
output until the next element or field name returns.

Lists can represent exponentially many elements by sharing a small number
of [physical pieces](../src/list.rs).
Trace the backing stores of stored slices and joined branches once per
collection, including unfinished concatenations.
Never iterate a generated range just to mark it.
Records likewise need only one visit per construction.

### Environments

A [scope](../src/heap/scope.rs) holds a sorted run of local names and
cell IDs, with a link to older bindings.
An empty capture needs no slot and a single captured cell fits inline.
New declarations have larger local IDs than their enclosing declarations.
Extending an environment merges adjacent runs while the older run belongs
to the same or a smaller power-of-two size class.
This bounds the number of links by the number of bits in a slice length.
A lookup picks the run by its smallest local and searches within it.

The capture plan specifies a subset of the environment, with no duplicates.
If the counts match, the machine can reuse the environment directly.
Otherwise projection looks up the selected cells and sorts them by local.
Small subsets fit in one run.
For wide subsets, preserve run boundaries where they allow storage sharing.
Many closures can need the same wide set of outer cells together with a
different parameter on each call.
Keeping the wide run separate lets them share its storage.
The heap pools equal arrays of at least 16 bindings.
Equality compares both names and cell IDs.
It never compares values or merges independent computations.

The marker follows each scope's parent and visits a shared array only once.
The pool contributes no roots.
After sweeping scopes, discard arrays held only by the pool before any
freed cell slot can be reused.
[Storage and lifetime tests](../src/heap/scope/tests.rs)

### Slot reuse

The [slot tables](../src/heap/table.rs) keep an occupancy bitmap.
A sweep compares it to the new marks one word at a time and drops only
newly dead objects.
A high surviving slot can keep the table wide without requiring each
sweep to access every empty slot.

## Scheduling and measurement

Automatic collection runs when either the object allowance or the
estimated buffer allowance is exhausted.
The second counter covers Unicode scalar arrays, constructed strings,
number digits, normalized field names, binding arrays and member arrays.
A generated length alone costs no buffer space.
The counters guide scheduling and give no bound on process memory.

The next interval depends on the surviving heap, with minimum allowances
of 4,096 objects and 1 MiB.
The collector also counts frames, physical backing stores and references
examined during marking.
This lets the interval grow with the cost of retracing a long control
stack or a growing list formed by repeated joins.
It trades more temporary storage for fewer repeated scans.
An observation that collected also gets a final sweep after its stack has
been unwound or discarded.
This lets a large temporary computation release its objects promptly.
Small observations can share one allowance.

`Evaluation::collect_garbage` runs a full collection between observations.
Use `Evaluation::statistics` before and after it to distinguish occupied
slots from reachable objects.
`peak_objects` includes garbage awaiting collection.
Object counts exclude interpreter frames, shared backing stores, arbitrary
precision numbers, code, cached files and the allocator's reserved space.
The [measurement workloads](../../../docs/testing.md#runtime-measurements)
show how to compare policies in the same build.

A long-lived list may accumulate a large set of materialized elements.
A captured binding can itself retain an arbitrarily large graph.
Pending continuations also retain their saved environments or operands.
Collection cannot bound memory when the live set itself keeps growing.

## Extending the evaluator

When a new operation suspends, what will it need after the next demand?
For example, `record.from_entries` keeps both its partial output and the
value of the current entry while waiting for the name.
The [native frame](../src/machine/native.rs) traces both, even though it
never demands the value.

- Store pending handles in a traced frame before returning control to the
  machine.
  Follow the same rule for handles inside Rust-owned containers.
- Account for a new buffer at construction and trace retained storage.
  Aliasing the buffer adds no allocation pressure.
  Missing a size estimate changes when collection runs.
  Missing a handle can let an unrelated computation reuse a live slot.
- In a [stress test](../tests/gc_semantics.rs), leave the pending frame as
  the only owner of an intermediate value.
  Compare with collection disabled and check that interruption and retry
  preserve the value's identity or the failure's origin.

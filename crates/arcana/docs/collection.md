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

A consumer can copy a `Handle` and drop the view that supplied it.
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
| Environment node | Both child maps of a branch or every cell in a leaf |
| Generator | Function or source record and all materialized cells |
| Control and frames | Environments, values, partial native results and comparison cursors |

A reachable cell being evaluated needs its original task even after a
continuation has finished using some of its inputs.
In `(|flag| [if flag then 42 else 0, [false]])(true)`, the selected branch
needs no bindings.
If the first element is interrupted, a [retry](../tests/gc_semantics.rs)
must still read `flag`, even after the sibling has allocated new cells.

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

An [environment](../src/heap/env.rs) maps local numbers to cell IDs.
The machine uses [`Bindings`](../src/heap/bindings.rs) to look up locals
and interpret capture plans in the unit that owns the code.
Maps with the same numeric keys and cell IDs can share storage even across
units in one evaluation.
Two cells with equal contents remain distinct.

The [compiler](../../arcana-computation/README.md#invariants) places new
declarations after all enclosing locals.
A call extends its closure's map with the parameters in declaration order.
Repeated arguments can bind several parameters to the same cell.
A capture plan selects a subset of names without duplicates.
If the counts match, the heap reuses the whole map without enumerating
the names.
Otherwise it looks up the selected cells without demanding them, sorts
the bindings by local and builds a map containing just those entries.
A result can then release the other cells when no other reader needs them.

Empty maps and single bindings fit inline.
Larger maps use immutable binary trees with up to 16 bindings per leaf.
For a map too large for a leaf, the left child gets the largest power of
two strictly below the total count.
The right child gets the rest.
For example, 35 entries split into 32 and 3, and the 32 split into two
leaves of 16.
Each branch stores the last local in its left child to guide lookup.
Both lookup and extension have depth bounded by the bits in a length.

Only one child at a split can need both old and new bindings on extension.
If the left child is complete, keep it without an index lookup and extend
the right child.
Otherwise fill the left child and build the right one from new bindings.
Appending one argument rebuilds at most one partial leaf and a path
of branches.
In `|i| arcanum [i, a, b, c]`, each call adds a fresh binding for `i`.
With [many outer bindings](../tests/collection.rs), the suspended payloads
can share all the full leaves of the closure's map.

Two independent projections can also produce identical subtrees.
To share them, the heap indexes leaves by their ordered bindings and
branches by their two child maps.
The split depends only on the number of bindings, so equal live maps
have the same root however they were built.
Across maps these shared nodes form a directed acyclic graph.
Following cells back to environments can still close a cycle.
Sharing saves space, but projecting a proper subset still requires looking
up the selected bindings and ordering them on each call.
Passing a changing argument in many positions can also change every leaf.

The marker visits each reachable node once, including its leaf buffer
or both children.
The two indexes supply no roots.
Before reusing any slots, remove every entry whose node went unmarked.
A dead branch can have two live children, and a dead leaf can contain
only live cells.
The [storage tests](../src/heap/env/tests.rs) refill the freed slots
and rebuild both kinds of node.

### Slot reuse

The [slot tables](../src/heap/table.rs) keep an occupancy bitmap.
A free slot is empty and unoccupied.
Reserving a slot for a [recursive definition](../src/heap/bindings.rs)
sets its occupancy bit and charges for one cell.
Only an occupied, empty slot can be initialized.
All reservations are filled in the same transition, before the next
possible collection.

A sweep compares the bitmap to the new marks one word at a time and drops
only newly dead objects.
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
`env_node_requests` counts requests to the two environment indexes.
Only a miss increments `env_nodes_allocated` and consumes an object allowance.
A new leaf also consumes the byte allowance for its array.
Collection can turn a later hit into a miss without changing the
[observation budget](evaluation.md#control-and-updates).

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

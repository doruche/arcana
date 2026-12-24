# Evaluating a checked unit

The [library](../README.md) retains one heap and one table of units for an
evaluation.
Each observation runs a [machine](../src/machine.rs) with a fresh control
stack and the same retained state.
The language rules are in the [reference](../../../reference/semantics.md).

## Code, computations and results

| Internal type | Meaning |
| --- | --- |
| `Site` | One expression in a particular IR unit |
| `Env` | A lexical scope with a link to its parent |
| `Thunk` | A site together with the environment in which to evaluate it |
| `Value` | A handle identifying an evaluation and a cell in its heap |
| `Data` | A result whose outer kind has been established |
| `Identity` | The fresh name carried by one Arcanum construction |

Two calls can evaluate the same site in the same environment and still
produce distinct results.
For example, `make() == make() where { make = || arcanum 0 }` is false.
Memoization belongs to a dynamically allocated cell.
An expression ID, even together with its environment, cannot serve as
the key.

Conversely, two different cells can return the same Arcanum.
The identity is part of the result and survives selection, passing an
argument and returning from a function.
Ordinary handles expose no equality operation to the consumer.

## Where work is deferred

The [heap](../src/heap.rs) stores environments and cells in flat tables.
A scope associates the current unit's binding IDs with handles.
A lookup walks lexical parents.
A function captures the environment at the lambda site.
On application, the machine checks the callee and arity, delays the
arguments in the caller's unit and environment, then extends the captured
environment with parameter bindings.
An argument handle can refer to a computation in a different unit.

A shared `delay` operation handles arguments, collection members and
Arcanum payloads.
A lexical reference can reuse the existing binding's handle.
Any other expression gets a fresh suspended cell.
A `where` block gives each definition its own cell with the same extended
environment, including definitions whose right-hand sides are references.
This permits forward and recursive references before any lookup occurs.

Constructing a record or list stores the resulting handles once.
For example, `p.token == p.token where { p = { token: arcanum 0 } }` is true.
Both selections reach the same stored member.
Reconstructing the record at each selection would change the result.

## Control and updates

The machine repeatedly takes one of three actions.

| Action | Next step |
| --- | --- |
| `Eval(thunk)` | Inspect the IR expression and return data, demand a cell or evaluate a child. |
| `Demand(value)` | Inspect a shared cell and follow the state rules below. |
| `Return(data)` | Resume the top frame or finish the observation if the stack is empty. |

A frame records the operation waiting for a result.
For instance, an index operation waits for a list before scheduling its
index expression.
It then demands the selected element directly.
A branch evaluates the selected expression without leaving a pending
operation for the unselected branch.

| State at demand | Action |
| --- | --- |
| `Suspended(thunk)` | Mark the cell evaluating, push its update frame and evaluate the thunk. |
| `Evaluating(site)` | Raise a cyclic-demand error at the unfinished computation. |
| `Ready(Ok(data))` | Return the shared outer result. |
| `Ready(Err(error))` | Propagate the shared cause. |

Every evaluating cell has one pending update frame.
On success that frame stores the result before resuming the surrounding
operation.
On error the machine records the failure in the cell of each remaining
update frame.
A completed observation leaves no cell evaluating.

For example, consider `b where { b = arcanum (decipher b) }`.

1. Demanding `b` completes the Arcanum and leaves its payload suspended.
2. Demanding the payload starts `decipher b`.
   The outer Arcanum is ready, so deciphering it demands the same payload.
3. Re-entry fails and only the unfinished payload receives the error.
   The consumer can still observe `b` and its original identity.

## Structural comparison

One [comparison](../src/machine/equality.rs) has a stack of pending member
pairs and a set of expanded collection pairs.
It checks the whole shape before scheduling members in reverse order so
the next pop follows the language's depth-first order.
A member can demand another equality expression with its own independent
comparison state.

The expanded set uses private collection IDs.
These follow constructed records and lists through aliases, including the
initial pair of operands which might have no shared cell of their own.
Using cell locations would miss a back edge through a computation that
returns an earlier collection.
This can change whether a later difference or error is reached first.
Even two references to the same collection need a first comparison since
a member can be a function or fail on demand.
[Regression examples](../tests/equality.rs)

## Resource lifetime

The stack grows with pending work, independently of the Rust call stack.
Dropping a table releases its entries without recursively following lexical
or member links.
The evaluation retains all allocated cells, scopes and units until dropped,
including intermediate work no longer reachable from an observed value.
An external view can keep its own primitive data and member handles alive.
Its handles require the original evaluation to make further observations.

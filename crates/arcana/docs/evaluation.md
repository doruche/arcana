# Evaluating a compiled unit

The [library](../README.md) retains one heap and one
[unit table](source-units.md) per evaluation.
Each observation runs a [machine](../src/machine.rs) with an empty
control stack and the same retained state.
Success, failure and interruption all empty the stack.
Its backing array stays available to later observations.
See the [language rules](../../../reference/dynamic-semantics.md).

## Code, computations and results

| Type | Meaning |
| --- | --- |
| `Site` | A source location in one compiled unit |
| `CodeId` | The address of a static `CodeEntry` in that unit |
| `CapturePlan` | The locals needed by a particular piece of code |
| `CellId` | A computation slot in this heap |
| `Env` | An immutable map from locals to cell IDs |
| `Task` | The work a suspended cell must be able to start or retry |
| `Handle` | An evaluation and a cell or generated element in it |
| `Data` | A result whose outer kind has been established |
| `View` | The part of that result available to a consumer |
| `Identity` | The fresh name carried by one Arcanum construction |
| `CollectionId` | A key for tracking a record or list through aliases |

The machine returns [`Data`](../src/value.rs) to `Evaluation::observe`.
Conversion to `View` hides whether a function is a closure or native.
Member handles, Arcanum identities and collection keys pass through unchanged.
A consumer can use collection keys to stop at back edges.
Only Arcanum identity determines language equality directly.

Two calls can run the same code in the same environment and still
produce distinct results.
For example, `make() == make() where { make = || arcanum 0 }` is false.
Memoization belongs to a dynamically allocated cell.
Using the code and environment as a cache key would merge those identities.

Conversely, two different cells can return the same Arcanum.
The identity is part of the result and survives selection, passing an
argument and returning from a function.
Ordinary handles expose no equality operation to the consumer.

## Where work is deferred

[Computation IR](../../arcana-computation/README.md) supplies the code
for one source unit.
[`Bindings`](../src/heap/bindings.rs) pairs the current environment with
the unit that owns the code.
Each name maps to a cell ID.
An argument cell can belong to a different source unit.

The same two operand forms serve call arguments, collection members and
Arcanum payloads.
`Reuse` looks up the binding's cell and forwards its handle.
`Delay` allocates a cell at the template's source origin.
Its task pairs the entry code ID with a captured environment.
Neither operation reads the cell's result.

A [capture plan](../../arcana-computation/docs/lowering.md#computing-free-locals)
names exactly the free locals of a piece of code, including reads in nested
functions and definitions.
`Bindings` gives the heap a lazy iterator over the plan's locals.
Projecting the environment keeps only the selected bindings.
For instance, in `|i, prev| [i + k]` the delayed element needs `i` and `k`.
Keeping `prev` as well could retain a chain of previous calls.

A closure identifies a unit and pairs a shared function definition with its
own captured environment.
The definition groups parameters, the body code ID and its capture plan.
After checking the callee and arity, the machine prepares the arguments in
the caller's unit and extends the closure's environment with the parameters.
Each parameter gets its argument's cell in order.
For instance, `f(b,a,b)` binds three names to two cells when `a` and `b`
refer to different cells.
The [shared storage](collection.md#environments) for those bindings is
independent of the order in which the body demands them.
Entering the body switches to the unit containing the lambda.

A `LetRec` first [reserves a slot](collection.md#slot-reuse) for every
definition, including those whose right-hand sides are references.
The resulting cell IDs extend the environment for the entire group.
Capturing an ID never reads its cell, so each definition can use the same
suspension constructor as a delayed operand, even for a forward reference.
Each suspension goes into its reserved slot with its final environment.
The machine then enters the body directly with its own projection of the
extended environment.
This also releases outer bindings needed only to create a suspension.
In `a where { a = b, b = a }` the body needs only `a`.
The cell for `a` already retains `b`, which in turn retains `a`.
A reference to `a` as a collection member would reuse that cell.

Constructing a record or list stores the resulting handles once.
For example, `p.token == p.token where { p = { token: arcanum 0 } }` is true.
Both selections reach the same stored member.
Reconstructing the record at each selection would change the result.

## Native calls and generated elements

The same [call operation](../src/machine/call.rs) applies a function from a
source call or a generated element.
After the arity check, a closure receives the delayed arguments as parameter
bindings.
A [native function](../src/machine/native.rs) takes a fixed-size array of
handles whose length specifies its arity.
It decides which handle to demand and what to save for the next step.
For example, generating a list demands the length and saves the function
for later, while field lookup demands the record before the name.
Each demand suspends the operation on the machine stack.
For a scan such as `record.from_entries`, the frame retains the current
index and partial output while the machine demands the entry and its name.
The new field reuses the original value handle.

A [list](../src/list.rs) can store a sequence of handles, represent a
generated range or join other lists.
`list.generate(n, f)` creates a descriptor carrying the call site and the
handle for `f`.
Reading the length or forming an element handle requires no call to `f`.
The first demand at an index allocates a cell for the call `f(index)`.
The generator remembers that cell by index, so aliases share its result
or failure.
The index argument and the element use the generation site as their origin.
The body of a callback still runs in its own source unit.

`record.entries` and `string.to_code_points` use the same per-index storage.
They retain the original record or a buffer of Unicode scalars.
Demanding an element creates just its entry record or exact number.
The entry's `value` field still points at the original computation, with
its original source location.

Concatenation combines the input shapes and reuses the member handles,
including those for indices that have never been demanded.
Joined lists form immutable height-balanced trees over nonempty pieces.
An append or prepend rebuilds only a path through the tree and shares
the remaining branches.
Lookup follows subtree lengths in logarithmic time in the number of pieces.
Checking the total length before each join bounds the height even if the
same piece occurs many times in a list.

## Control and updates

The machine repeatedly takes one of three actions.

| Action | Next step |
| --- | --- |
| `Eval(unit, code, env)` | Execute an action directly in its lexical environment. |
| `Demand(value)` | Inspect a shared cell and follow the state rules below. |
| `Return(data)` | Resume the top frame or finish the observation if the stack is empty. |

When a code entry requests its first input with `Action::Eval`, the
machine pushes a `Continue` frame holding the site, the saved environment
and the continuation.
The first input still runs in the current environment.
The saved one can be smaller.
While waiting for a callee, the frame needs only the argument expressions'
free locals.
A call with no arguments saves an empty environment.
A conditional saves the union of the two branches' free locals.

A successful return enters the continuation with one outer value.
A branch chooses the next code entry and leaves no extra frame.
Applying a closure enters the body directly in its defining unit.
In both cases the result goes to the operation already waiting for it.
An index operation checks that it has a list and holds that list in an
`Index` frame while requesting the index.
The frame then demands the selected element directly.

[Lowering](../../arcana-computation/docs/lowering.md#demands-and-continuations)
specifies how each operator uses its first input.
For arithmetic and indexing, the machine checks the first value before
saving it, so the frame holds a number or a list respectively.
An equality comparison can save any outer value while waiting for the
right operand.

Each cell retains its original site throughout the following transitions.

| State at demand | Action |
| --- | --- |
| `Suspended(task)` | Start an expression or a generated call and return an update token. |
| `Evaluating` | Raise a cyclic-demand error at the unfinished computation's site. |
| `Ready(Ok(data))` | Return the shared outer result. |
| `Ready(Err(error))` | Propagate the failure with its saved context. |

The heap owns the cell states.
When the heap starts a computation, the machine saves its `Update` in a
frame before evaluating the task.
Completing or cancelling the cell consumes that token.
If the collector has disconnected a [dead target](collection.md#tracing),
consuming its token leaves the heap unchanged.
On success the machine completes the cell before resuming the surrounding
operation, and on failure it completes each pending update as it unwinds.
A completed observation leaves no cell evaluating.

For `observe_with_budget` the machine [estimates work](../src/machine/budget.rs)
before each transition.
Every step consumes at least one unit.
Constructing wide collections, capturing environments, copying strings,
converting Unicode scalars and working with large integers can consume more.
The estimates use existing lengths, digit counts and capture counts.
Even a single delayed element can need many different bindings.
While waiting for a callee the machine saves the union of its arguments'
free locals.
The argument list itself records the total across its individual templates.
This lets the machine estimate the cost of preparing arguments without
looking up the instruction that started the call.
Costs can overestimate the work if several templates reuse an environment.
Inspecting the shape of a generated list remains cheap regardless of its
logical length.

If the next step exceeds the remaining budget, the machine exhausts the
budget and cancels pending updates.
It restores their surviving cells to `Suspended` with the original tasks.
A retry starts those computations afresh.
Completed cells and file lookups remain shared.
The estimates give no hard time or memory bound.
A single transition can still load a file or perform expensive arithmetic.

For example, consider `b where { b = arcanum (decipher b) }`.

1. Demanding `b` completes the Arcanum and leaves its payload suspended.
2. Demanding the payload starts `decipher b`.
   The outer Arcanum is ready, so deciphering it demands the same payload.
3. Re-entry fails and only the unfinished payload receives the error.
   The consumer can still observe `b` and its original identity.

## Failure context

An [error](../src/error.rs) shares its cause and retains selected locations
on the path to that cause.
Each frame holds the work to resume on success and optional
[context](../src/machine/context.rs) to report on failure.
Returning a value or cancelling a demand discards that frame's context.

Calls that return to the same frame share its context.
For example, in `1 + f(x)`, the addition waits for the result of `f`.
If `f` returns `g(x)` directly, the addition is still the only operation
waiting for that result.
The frame remembers the first and last calls that crossed unit boundaries,
reporting a repeated site only once.
This can locate both a call into a library and a failing precondition
inside a callback.
Intermediate calls can disappear.
Even a long chain of tail calls across files takes constant space for
these notes.
Pending additions or cell updates can still need a frame each.

A file reference or a demand across units can also record the site of
the request on the waiting frame.
For instance, demanding a delayed argument can lead from a function body
back to its caller.
If the requested cell starts work, its own update sits above that frame.
On failure the machine unwinds from the inside out.
It caches the cell's failure before adding the requesting site's note.

An update for a delayed call also records the call site unless it is
already the primary diagnostic or the next note.
Lowering records whether the delayed expression is a call.
When starting a suspended expression, the machine saves that call site
on the update frame, independently of the weak destination.
A generated element also originates at a call but starts a generated task,
so its update adds no such note.
A branch that later enters a call shares the branch's update and adds no
separate local call note.
This identifies a failing model constructor such as `leg(cove, 0)` even
if its precondition calls `core.require` in another unit.

Suppose the entry has two fields `{ a: <./a>, b: <./b> }`.
Files `a` and `b` both contain `<./shared>`, and `shared` contains `<./bad>`.
If `bad` contains `1 / 0`, observing `a` first raises a division by zero.
The root of `bad` saves that cause, and the root of `shared` saves it with
the location of `<./bad>`.
Observing `b` now reuses this suffix and adds the locations in `b` and the
entry.
The resulting path contains no reference from `a`.
[Cross-unit examples](../tests/units/context.rs)

Once an observation returns a view, its stack is gone.
Observing a field handle later can recover the failure saved for that field
without reconstructing how the consumer reached it.

## Structural comparison

One [comparison](../src/machine/equality.rs) has a stack of cursors and a
set of expanded collection pairs.
It checks the whole shape before adding a cursor.
Each cursor emits one pair of members at a time in depth-first order.
List cursors keep both lists and advance by index.
Record cursors hold both sets of fields sorted by name.
This lets a first difference end a comparison even when the remaining
list elements would be too numerous to store.
A member can demand another equality expression with its own independent
comparison state.

The last index or field visited by each active cursor gives the current
path through the two collections.
If comparison or a member demand fails, the comparison adds a note such as
`while comparing .a[1]` at the equality expression.

The expanded set uses collection IDs.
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
Errors can outlive the table and share tails of the same path.
Dropping a path releases its unshared prefix iteratively.
The [collector](collection.md) reclaims cells, environment nodes and generators
unreachable from the unit roots and the current observation.
Compiled units and the results of file lookups persist for the evaluation.
An external view can keep its own primitive data and member handles alive.
Its handles require the original evaluation to make further observations.

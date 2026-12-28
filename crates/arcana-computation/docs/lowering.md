# Lowering to Computation IR

The [lowering pass](../src/lower.rs) takes the structural tree from
[Bound IR](../../arcana-bound/README.md).
It decides which expressions need handles and which results to request
first.
The [input analysis](../src/inputs.rs) then derives the locals to save
from the generated code.
The [machine](../../arcana/docs/evaluation.md) supplies the runtime handles,
checks values and records results.

## Traversal

The compiler queues the root, then emits one action per queued expression.
An action assigns IDs to the child operations it needs and queues them in
that order.
It never follows a reference to a definition.
Neither the allocation order of the checked tree nor the order of these
jobs determines when an operation runs.

Before visiting children, choose the operation for this expression.
For an `if` whose condition is a literal Boolean, follow the selected arm.
Repeat for nested literal tests.
The compiler keeps the original expression as the possible origin of a
delayed handle.
Only the surviving operation contributes declarations and reads.
A variable, a call or any other computation used as a condition retains
the branch and both alternatives.

On entry to a lambda or `where`, allocate a local for every declaration
before preparing any child.
References and their targets can now use the same local, including a
reference to a later definition.
The parent decides whether each child needs a code ID.
For instance, `[x]` reuses the cell for `x`, while `[x + 1]` delays a new
computation whose first input forces `x`.
The right-hand side in `y = x` also needs a force at its own source range.
This lets a demand enter `y` before following the reference to `x`.
An alias cycle then reports the location of the computation it re-enters.

The decision to forward a local uses the original operand in Bound IR.
An action that forces a local can also implement a larger expression.
Likewise, the source site records whether the original expression was a call.
The evaluator can recover a delayed call's location without recognizing
the instructions used to implement it.

The root, definitions and newly delayed operands have templates.
A template retains its own origin as well as a code ID.
Each action has a site for reporting errors in that operation.
An integer stores its digit range separately, just as a source reference
stores the range of its contents.
For example, in `[if true then <./item.arc> else null]`, the member's
origin covers the whole conditional.
The `Load` site covers `<./item.arc>` and the resolver receives only
`./item.arc`.

## Demands and continuations

In `(if p then f else g)(x)` the call first needs a function.
It saves the handle for `x` while evaluating the conditional.
The conditional in turn saves `f` and `g` while demanding `p`.
A successful Boolean selects one of those computations.
Only when that result is a function of arity one can the outer call use
its argument.

The same structure specifies the left input of an operation.
For `false and (1 / 0)` the short-circuit continuation returns `false`.
For `false + (1 / 0)` the arithmetic continuation fails its number check.
Neither schedules the division.
A continuation describes what to do with a successful outer value.
Further work that depends on that value, such as comparing two records
field by field, belongs to the machine.

## Checking assembled code

The compiler assembles the emitted entries in `Unit::from_code`.
Before input analysis, debug builds and this crate's unit tests run an
independent [structural check](../src/check.rs).
It visits structural children with an explicit stack, rejecting missing,
repeated and unreachable entries.
An entry's scope is the ordered list of locals on the path to it.
Each child remembers the length of that list so the check can restore it
between siblings.
New locals must follow all the active ones and be fresh across the unit.

In `[|x| x, || null]`, the traversal visits the declaration of `x` before
the second function.
That function still cannot read `x`.
The [negative tests](../src/check/tests.rs) introduce this error after
lowering to exercise the check independently of name resolution.

The check also validates site IDs, UTF-8 ranges, decimal digits and
source reference delimiters.
Origins, operation sites and spellings can have distinct ranges.
The compiler remains responsible for matching sites to the original
expressions, marking calls and preserving demand order and sharing.

## Computing free locals

The input analysis starts at the root template and walks the code with
an explicit stack.
Each code entry has one structural parent, with the root template
supplying the edge to the first action.
Recursive links pass through locals.
Both `Force` and `Reuse` read one local, even though only `Force` demands it.
The analysis visits a `where` body before its definitions, and the first
input of an `Eval` before its continuation.
Each projection covers a contiguous interval of this traversal.

The analysis overwrites every plan before publishing a unit, including
the empty plan at the root.
It counts reads in every emitted definition, even one the body never uses.

```arcana
|xs| [|| (42 where { dead = xs }), || (if true then 42 else xs)]
```

The first inner function captures `xs` for the definition of `dead`.
That one binding can keep an entire list reachable.
The second has no captures because branch selection removes its only
read of `xs`.

The analysis sums the plan lengths for each action and argument list.
For `|f, x| f([x], [x])`, the `Eval` saves `x` once while waiting for `f`.
Preparing the arguments captures it twice, once per delayed list.
Precomputing these totals lets the [machine](../../arcana/src/machine/budget.rs)
estimate work without scanning the operands or expanding the plans.
An edit to a single nested operand can change a closure, a waiting call
and a delayed argument together.
The [rebuilding test](../src/inputs.rs) changes a read in the generated
code without changing any source locations and checks all three plans.

A function with many parameters can return many nested functions that all
use those parameters.
Storing one flat array of locals per closure would take 100 million
entries for the [10,000 by 10,000 example](../tests/lowering.rs).

The [capture table](../src/captures.rs) stores an event for each declaration
and read, in traversal order.
A read links to the previous event for that local.
A declaration links to itself.
For a half-open interval `[start, end)`, emit the locals whose reads in the
interval have a predecessor before `start`.

1. Every read after the first read of a given local has a predecessor
   inside the interval.
2. The first read has a predecessor outside exactly when its declaration
   lies outside.
   A declaration always precedes its reads.

In `|x| [x, || [x, x]]`, the inner closure's first read links to the
first list element, outside the inner interval.
The second read links to the first inner read.
The inner closure captures `x` once, while the outer closure captures
nothing because its interval includes the declaration.

| Boundary | Interval |
| --- | --- |
| Suspended operand | The operand |
| Function body at closure creation | The whole lambda, including parameter declarations |
| Definition | Its right-hand side, excluding the group's declarations |
| Recursive body | The body, excluding the declarations and their right-hand sides |
| Waiting continuation | The rest of the operation after its first input |

For `a where { a = b, b = 1 }`, the body receives `a`.
The suspension for `a` already retains `b`.
In `x where { a = b } where { b = 0, x = 42 }`, the inner group needs
`b` to construct the suspension for `a`.
Its body needs only `x`.
Projecting the body separately also releases outer bindings that were
needed only by a right-hand side.

## Indexing the intervals

A plan stores its start and the number of free locals.
The count lets the machine reuse an environment when the whole set is
needed and skip a closed interval entirely.
It also lets a [budgeted observation](../../arcana/docs/evaluation.md#control-and-updates)
estimate work before allocating environments.

A temporary Fenwick tree counts predecessors by position.
Its capacity doubles as events arrive.
Only the new root covers events already seen, so its initial count is
the number of those events.
At the end of an interval, query the number of predecessors before `start`.
All `start` earlier events contribute exactly one each, since every link
points backwards or to itself.
Subtracting `start` gives the number of free reads in the interval.
The pass discards the counts after constructing the plans.

A reverse pass records the minimum predecessor in each forward block.
At event `i` the block ends just before `i | (i + 1)`.
A block whose minimum is at least `start` cannot contribute a free read.
The iterator skips that block, otherwise it checks one event.
It stops after the recorded number of results.
This skips long stretches of local declarations or repeated reads between
two free names, even when many nested plans overlap.

The indexes and plans use linear space.
A count query takes logarithmic time.
Inserting an event takes amortized logarithmic time, including the linear
work each time the table doubles.
Enumerating a plan can visit many blocks to find one free local.
For example, in `|a0, …| || |b0, …| a0` with 1,023 parameters in each
named group, the iterator inspects 56 events to find the middle function's
only capture.
The [index test](../src/captures.rs) compares every interval of short
predecessor sequences with a direct scan.
The [capture tests](../tests/captures.rs) derive the expected sets from
source ranges independently of event order.

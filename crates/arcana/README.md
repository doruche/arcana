# arcana

Use `evaluate(source)` for UTF-8 text in memory or `load(path)` for files
with explicit file references.
Supply named dependencies with `evaluate_with(source, directory, dependencies)`
or `load_with(path, dependencies)`.
Each checks and compiles the entire entry into an independent `Evaluation`.
Observe its root to learn the outer kind, then choose which members to read.

```rust
use arcana::{ErrorKind, View, evaluate};

let mut eval = evaluate("{ answer: 6 * 7, bad: decipher null }").unwrap();
let View::Record(fields) = eval.observe(eval.root()).unwrap() else {
    panic!("expected a record")
};

let bad = fields.get("bad").unwrap();
assert_eq!(eval.observe(bad).unwrap_err().kind(), ErrorKind::TypeMismatch);

let answer = fields.get("answer").unwrap();
let View::Number(n) = eval.observe(answer).unwrap() else {
    panic!("expected a number")
};
assert_eq!(n.as_i64(), Some(42));
```

## Observations

A `Handle` identifies a computation in one evaluation.
Copying it preserves sharing without triggering evaluation.
`observe` demands its outer value and returns an owned `View` of one layer.

| View | What a consumer can read |
| --- | --- |
| `Null`, `Boolean`, `String` | The complete primitive value |
| `Number` | An exact rational, displayed as an integer or reduced fraction |
| `List` | Length and element handles in index order |
| `Record` | Length, NFC names and field handles in construction order |
| `Arcanum` | An opaque, hashable `Identity` and a payload handle |
| `Function` | The function kind, for both closures and native functions |

`View::type_name` gives the lowercase name used by `core.type`.
`View::kind` gives the spelling used in diagnostics.
`get`, `iter` and `payload` return handles without demanding the members.
A missing field or index yields `None` in Rust and an error when selected
in Arcana source.
Express calls and composition in the source.

Views and child handles remain usable across observations, including
failures.
A handle from another evaluation yields `ForeignHandle`.
The route example follows a cycle using Arcanum identities.
Run it with `cargo run --locked -p arcana --example route`.
Records and lists can also be recursive.
Use `Record::id` and `List::id` to detect a collection already on the current
path without conflating it with a structurally equal collection.
A traversal that produces fresh collections can still diverge.

`Evaluation::origin` gives the source range of a handle's computation without
evaluating it.
For a field such as `answer: f(42)` this locates the call.
For `answer: x` it can locate the expression bound to `x` since a lexical
reference can reuse its handle.
For a generated list the origin of an element is the call that generated
the list, such as `list.generate` or `record.entries`.
Concatenating lists preserves the original element handles and origins.

## Files and lifetime

Pass a fresh provider to `evaluate_with` or `load_with` for each evaluation.
For local `arcana.toml` projects and toolchain libraries, use
`arcana_project::Projects`.

```rust,no_run
use arcana_project::Projects;

let mut eval = arcana::load_with("app/main.arc", Projects::default())?;
let root = eval.observe(eval.root())?;
# Ok::<(), arcana::Error>(())
```

`<./cities.arc>` names a sibling file.
`<geo/cities.arc>` uses the dependency named `geo` in the file containing
the reference.
`load` alone has no named dependencies.
Both ways of reaching the same canonical file share one result in the
evaluation.
The toolchain's core project can also resolve private native units.
These supply ordinary function values.
For example, `<core/main.arc>.type([1 / 0])` yields `"list"` without
observing the element.

`evaluate` rejects any demanded reference with `InvalidReference`.
Use `evaluate_with` to give in-memory source the same lookup rules as a file
in an existing directory.
The entry still appears as `<memory>` in diagnostics and has no file path.

Use trusted sources when enabling references.
References can name any regular file accessible to the process.
Targets are checked on demand and the evaluation remembers lookups,
including failures.
Start a fresh evaluation to reload files.

An observation can diverge.
For optional work such as a diagnostic preview, use `observe_with_budget`
to limit interpreter work and retry unfinished computations later.
Large operations can consume multiple budget units in one step.
Even one deferred member can need a large set of captured bindings.
A step can still perform expensive arithmetic or file I/O.
Automatic garbage collection reclaims unreachable computations.
All returned handles remain valid in the same evaluation.
A reachable generator keeps its materialized elements, including failures.
A live graph or a large pending computation can still exhaust memory.
Errors retain their causes and source locations independently.
An invalid reference or unavailable name points to the reference itself.
A manifest diagnostic identifies the manifest path and byte range.
`Error::kind` identifies the failure and `Error::context` lists selected
locations that led to it, from the outermost demand inward.
An observation starts a fresh demand path.
Calls in tail position can leave out intermediate locations, including
calls between files.
`ErrorKind::ExplicitError` preserves a program's message in its first
diagnostic.
`ErrorKind::InvalidArgument` reports a value of the required kind that an
operation cannot accept, such as a negative list length.
Use `format!("{error:#}")` to display all retained locations.

## Measuring an evaluation

`Evaluation::statistics` reports interpreter steps, peak stack depth, allocation
counts, occupied heap slots and collection costs.
An environment can share nodes with other environments.
`env_node_requests` counts requests for nodes, including hits in the heap's
sharing tables.
`env_nodes_allocated` counts new nodes and can vary with collection policy.
Calling `collect_garbage` explicitly leaves just the objects reachable from
the unit roots, without evaluating any of them.
Reclaimed slots can be reused.
Process memory also includes reserved space, source files and other buffers.

```rust
let mut eval = arcana::evaluate("f(42) where { f = |x| x }")?;
let _ = eval.observe(eval.root())?;
eval.collect_garbage();
let stats = eval.statistics();
assert_eq!(stats.heap.cells, 1);
assert_eq!(stats.heap.env_nodes, 0);
# Ok::<(), arcana::Error>(())
```

Use `set_collection_policy` to compare the default automatic policy with
`CollectionPolicy::Disabled` or, for small inputs, `CollectionPolicy::Stress`.
Stress mode collects before every interpreter transition.
The policy has no effect on the observation budget.

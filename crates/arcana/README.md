# arcana

Use the Rust library to check one Arcana entry and choose which parts of its
result to observe.
Each call to `evaluate` or `load` creates an independent `Evaluation`.

```rust
use arcana::{ErrorKind, View, evaluate};

let mut eval = evaluate("{ answer: 6 * 7, bad: decipher null }")?;
let View::Record(fields) = eval.observe(eval.root())? else {
    panic!("expected a record")
};

let bad = fields.get("bad").unwrap();
let answer = fields.get("answer").unwrap();
assert_eq!(eval.observe(bad).unwrap_err().kind(), ErrorKind::TypeMismatch);
let View::Number(n) = eval.observe(answer)? else {
    panic!("expected a number")
};
assert_eq!(n.as_i64(), Some(42));
# Ok::<(), arcana::Error>(())
```

## Entry points

`evaluate(source)` takes UTF-8 text in memory.
It has no file origin or access to the filesystem.
A demand for a source reference in this entry fails with `InvalidReference`.

`load(path)` takes the path of a regular file.
Use it with trusted sources since references can name any regular file
accessible to the process.
Relative references start in the canonical directory of the referring file.
Both entry points check the complete entry immediately.
A target goes through the same checks on its first demand.

```no_run
let mut eval = arcana::load("main.arc")?;
let view = eval.observe(eval.root())?;
# Ok::<(), arcana::Error>(())
```

A file evaluation remembers the first lookup of each requested path and the
first read and check of each canonical file, including failures.
A path first requested later can still observe changes to the filesystem.
Start a fresh evaluation to reload the entry and retry failed lookups.

## Observations

`root()` returns a `Value`, an opaque handle to a computation in the
evaluation.
`observe(value)` demands its outer value and returns an owned `View`.
A retained view and its child handles remain usable across subsequent
observations, including ones that fail.
A handle from a different evaluation yields `ForeignValue`.

| View | What a consumer can read |
| --- | --- |
| `Null`, `Boolean`, `String` | The complete primitive value |
| `Number` | An exact rational with a signed numerator and a positive denominator |
| `List` | Length and element handles in index order |
| `Record` | Length, NFC names and field handles in source order |
| `Arcanum` | An opaque, hashable `Identity` and a payload handle |
| `Function` | The function kind |

`get`, `iter` and `payload` leave the corresponding values deferred.
A missing field or index returns `None` from the Rust lookup methods.
Demanding the corresponding selector in Arcana code produces an error.

`Number` displays an integer or a reduced fraction such as `-3/4`.
`as_i64` and `as_u64` return `None` for fractions and out-of-range integers.
`numerator` and `denominator` give exact components as borrowed big integers.

Express calls and composition in the Arcana source.
The Rust consumer can revisit an existing construction along different paths.

```rust
use arcana::{View, evaluate};

let mut eval = evaluate("a where { a = arcanum a }")?;
let View::Arcanum(outer) = eval.observe(eval.root())? else {
    panic!("expected an Arcanum")
};
let View::Arcanum(inner) = eval.observe(outer.payload())? else {
    panic!("expected the same Arcanum")
};
assert_eq!(outer.identity(), inner.identity());
# Ok::<(), arcana::Error>(())
```

The route example uses a set of identities to follow links around a cycle.
Run it with `cargo run --locked -p arcana --example route`.
It prints Meadow and Harbor once each.
An arbitrary record or list can itself be recursive, so tracking Arcanum
identities alone suffices only for particular data models.

## Failures and lifetime

`Error::kind` distinguishes file, frontend, evaluation and handle failures.
`path`, `source_text` and `diagnostics` describe the original failure.
An I/O failure exposes its underlying error via `std::error::Error::source`.

`Error::context` explains what led to the failure, from the outermost
demand inward.
For example, a missing file can have a note pointing to the `<…>` that
requested it, and a comparison can name the member that failed.
Each note's range belongs to its own source text.

```rust
use arcana::{ErrorKind, evaluate};

let source = "{ a: [1, false] } == { a: [1, 2] }";
let mut eval = evaluate(source)?;
let error = eval.observe(eval.root()).unwrap_err();
drop(eval);

assert_eq!(error.kind(), ErrorKind::TypeMismatch);
let location = error.context().next().unwrap();
assert_eq!(location.note().message, "while comparing .a[1]");
let range = location.note().range.clone();
assert_eq!(location.source_text().slice(range), Some(source));
# Ok::<(), arcana::Error>(())
```

The error retains the cause and its context after the evaluation is dropped.
Display includes source positions when available and abbreviates long paths.
Use `format!("{error:#}")` to include every location.
Observing a retained handle starts a new demand.
Consumers that need a record of earlier navigation can track the field names
and indices they follow.

One observation may evaluate many expressions, open files or diverge.
The evaluator has no step budget or cancellation mechanism.
It retains loaded units, scopes and computations until the evaluation is
dropped.
The consumer controls the lifetime of the evaluation and of any retained views.
See `docs/evaluation.md` in this crate for the internal evaluation model.

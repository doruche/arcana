# arcana

Use `evaluate(source)` for UTF-8 text in memory or `load(path)` for a
local file.
Both check the entire entry and return an independent `Evaluation`.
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

A `Value` is an opaque handle to a computation.
`observe` returns an owned `View` of one layer.

| View | What a consumer can read |
| --- | --- |
| `Null`, `Boolean`, `String` | The complete primitive value |
| `Number` | An exact rational, displayed as an integer or reduced fraction |
| `List` | Length and element handles in index order |
| `Record` | Length, NFC names and field handles in source order |
| `Arcanum` | An opaque, hashable `Identity` and a payload handle |
| `Function` | The function kind |

`get`, `iter` and `payload` leave member computations deferred.
A missing field or index yields `None` in Rust and an error when selected
in Arcana source.
Express calls and composition in the source.

Views and child handles remain usable across observations, including
failures.
A handle from another evaluation yields `ForeignValue`.
The route example follows a cycle using Arcanum identities.
Run it with `cargo run --locked -p arcana --example route`.
A record or list can itself be recursive, so tracking Arcanum identities
alone suffices only for particular data models.

## Files and lifetime

Use `load` with trusted sources.
References can name any regular file accessible to the process.
Targets are checked on demand and the evaluation remembers lookups,
including failures.
Start a fresh evaluation to reload files.
An in-memory entry has no file origin and a demanded reference fails
with `InvalidReference`.

An observation can diverge.
The evaluation retains its storage until dropped.
Errors retain their causes and source locations independently.
`Error::kind` identifies the failure and `Error::context` lists locations
that led to it, from the outermost demand inward.
Use `format!("{error:#}")` to display long paths in full.

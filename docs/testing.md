# Testing Arcana

Run the workspace checks from the repository root with the
[pinned Rust toolchain](../rust-toolchain.toml).

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo test --workspace --locked --release
RUSTDOCFLAGS='-D warnings' cargo doc --workspace --locked --no-deps
python3 scripts/check-rustdoc.py target/doc
cargo run --quiet --locked -p arcana --example route
```

The [route example](../crates/arcana/examples/route.rs) prints `Meadow`
and `Harbor` once each, on separate lines.
[CI](../.github/workflows/ci.yml) runs these checks on Linux for pushes
and pull requests and runs the debug tests on macOS as well.

The [link check](../scripts/check-rustdoc.py) uses the Python 3.9+ standard
library.
It checks local files and anchors in generated crate pages without making
network requests.
If you use a custom Cargo target directory, pass its `doc` directory.

## Choosing a test

For an observable language change, update the relevant
[conformance examples](../reference/conformance/README.md) and exercise
the behavior in the crate responsible for it.
The Markdown examples describe expected outcomes.
Cargo runs the Rust tests and documentation examples.

| Behavior | Tests |
| --- | --- |
| Byte offsets and positions | [Source locations](../crates/arcana-source/tests/locations.rs) |
| Token boundaries and grouping | [Tokens](../crates/arcana-parser/tests/tokens.rs) · [Grammar](../crates/arcana-parser/tests/grammar.rs) · [Operator pairs](../crates/arcana-parser/tests/operators.rs) |
| Tree and binding invariants | [Syntax storage](../crates/arcana-syntax/tests/storage.rs) · [IR builder](../crates/arcana-ir/tests/builder.rs) |
| Name resolution and lowering | [Static semantics](../crates/arcana-semantics/tests/conformance.rs) · [Expression roles and ranges](../crates/arcana-semantics/tests/expressions.rs) |
| Observable results and failures | [Demand order](../crates/arcana/tests/conformance.rs) · [Numbers](../crates/arcana/tests/numbers.rs) · [Equality](../crates/arcana/tests/equality.rs) |
| Sharing and retained handles | [Observations](../crates/arcana/tests/observation.rs) · [Deep demands](../crates/arcana/tests/depth.rs) |
| File and dependency lookup | [Resolution](../crates/arcana-resolver/tests/resolution.rs) · [Projects](../crates/arcana-project/tests/projects.rs) |
| Shared results across projects | [Project evaluation](../crates/arcana/tests/units/projects.rs) |
| Files and cross-unit errors | [Loading](../crates/arcana/tests/units/main.rs) · [Demand paths](../crates/arcana/tests/units/context.rs) |
| Command output and exit status | [CLI driver](../crates/arcana-cli/tests/driver.rs) · [Project commands](../crates/arcana-cli/tests/projects.rs) |

For a focused run, select the package and integration test by name.

```sh
cargo test --locked -p arcana-semantics --test resolution
cargo test --locked -p arcana --test units
```

## Generated cases

The [resolution test](../crates/arcana-semantics/tests/generated.rs) finds
the smallest enclosing source interval declaring each name and compares
that result with the binding selected by the resolver.

The [runtime tests](../crates/arcana/tests/generated.rs) use ring lengths
and marker positions to predict which member determines a comparison.
They also vary the order of observations and check which Arcanum identities
a closure shares across calls.

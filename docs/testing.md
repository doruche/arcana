# Testing Arcana

Run the workspace checks from the repository root with the
[pinned Rust toolchain](../rust-toolchain.toml).

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo run --quiet --locked --bin arcana -- test
git ls-files -z -- '*.arc' | xargs -0 cargo run --quiet --locked --bin arcana -- fmt --check --
cargo test --workspace --locked --release
RUSTDOCFLAGS='-D warnings' cargo doc --workspace --locked --no-deps
python3 scripts/check-rustdoc.py target/doc
cargo run --quiet --locked -p arcana --example route
```

The [formatting check](../crates/arcana-cli/README.md#formatting-source)
selects tracked files across all projects, including the CLI templates.
A plain `arcana fmt` stops at nested project boundaries.

The [route example](../crates/arcana/examples/route.rs) prints `Meadow`
and `Harbor` once each, on separate lines.
[CI](../.github/workflows/ci.yml) runs these checks on Linux for pull requests
and pushes to `main`.
It also runs the debug tests and Arcana suites on macOS.

The [link check](../scripts/check-rustdoc.py) uses the Python 3.9+ standard
library.
It checks local files and anchors in generated crate pages without making
network requests.
If you use a custom Cargo target directory, pass its `doc` directory.

## Arcana suites

The release tests also [run the workspace suite under every collection
policy](../crates/arcana-test/tests/collection.rs).
The stress run collects before each transition.
All three runs must pass the same cases in the same order, with the same
origin file and range for each case.
Within one build, also compare cell and generator allocations, environment
node requests, step count and maximum control stack depth across policies.
A [shared node](../crates/arcana/docs/collection.md#environments) can be
collected between requests, so physical node allocations can differ.
To repeat just this comparison use
`cargo test --locked --release -p arcana-test --test collection`.

The [workspace suite](../tests/main.arc) exercises
[computations](../tests/computation.arc),
[the route model](../examples/route/tests/main.arc),
[dependencies](../examples/dependencies/app/tests/main.arc),
[Grey Sound Rescue](../examples/world/tests/main.arc) and the
[core](../library/core/tests/main.arc),
[standard](../library/std/tests/main.arc) and
[test](../library/test/tests/main.arc) libraries.
[Register new groups](test-suites.md#organizing-a-suite) explicitly in a suite.
The [root project](../arcana.toml) gives the example projects local names.
Use the workspace binary for these checks.
An installed CLI grants the [native dependency](projects.md#native-units-in-core)
only to the copy of core installed with it.

```sh
cargo run --quiet --locked --bin arcana -- test --list
cargo run --quiet --locked --bin arcana -- test --filter route.harbor
cargo run --quiet --locked --bin arcana -- test --filter core.record
cargo run --quiet --locked --bin arcana -- test --filter std.references
cargo run --quiet --locked --bin arcana -- test --filter world.dispatch
cargo run --quiet --locked --bin arcana -- test library/test/tests/main.arc
```

Use Arcana for model properties and library behavior.
Keep independent Rust checks for the protocol and runner, expected language
errors and details of the public Rust API.
The Rust [route example](../crates/arcana/examples/route.rs) embeds the same
[model](../examples/route/main.arc) that the Arcana suite tests.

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
| Layout, source preservation and file updates | [Formatting](../crates/arcana-fmt/tests/format.rs) · [Format command](../crates/arcana-cli/tests/fmt.rs) |
| Tree and binding invariants | [Syntax storage](../crates/arcana-syntax/tests/storage.rs) · [Bound IR builder](../crates/arcana-bound/tests/builder.rs) |
| Name resolution and Bound IR | [Static semantics](../crates/arcana-semantics/tests/conformance.rs) · [Expression roles and ranges](../crates/arcana-semantics/tests/expressions.rs) |
| Computation IR | [Structural checks](../crates/arcana-computation/src/check/tests.rs) · [Demands and suspension boundaries](../crates/arcana-computation/tests/lowering.rs) · [Capture plans](../crates/arcana-computation/tests/captures.rs) |
| Observable results and failures | [Demand order](../crates/arcana/tests/conformance.rs) · [Numbers](../crates/arcana/tests/numbers.rs) · [Equality](../crates/arcana/tests/equality.rs) |
| Sharing and retained handles | [Observations](../crates/arcana/tests/observation.rs) · [Deep demands](../crates/arcana/tests/depth.rs) |
| File and dependency lookup | [Resolution](../crates/arcana-resolver/tests/resolution.rs) · [Projects](../crates/arcana-project/tests/projects.rs) |
| Shared results across projects | [Project evaluation](../crates/arcana/tests/units/projects.rs) |
| Native calls, generated lists and interrupted scans | [Native evaluation](../crates/arcana/tests/native.rs) |
| Library errors and callback origins | [Toolchain libraries](../crates/arcana/tests/units/libraries.rs) |
| Files and cross-unit errors | [Loading](../crates/arcana/tests/units/main.rs) · [Demand paths](../crates/arcana/tests/units/context.rs) |
| Environment storage | [Projection, sharing and slot reuse](../crates/arcana/src/heap/env/tests.rs) · [Calls and interruption](../crates/arcana/tests/collection.rs) |
| Garbage collection | [Heap accounting and reuse](../crates/arcana/tests/collection.rs) · [Stress and sharing](../crates/arcana/tests/gc_semantics.rs) |
| Optional observations and retries | [Observation budgets](../crates/arcana/tests/budget.rs) |
| Suite traversal and Boolean checks | [Test runner](../crates/arcana-test/tests/runner.rs) |
| New projects and test reporting | [Templates](../crates/arcana-cli/tests/new.rs) · [Test command](../crates/arcana-cli/tests/test_command.rs) |
| Command output and exit status | [CLI driver](../crates/arcana-cli/tests/driver.rs) · [Inspection](../crates/arcana-cli/tests/inspect.rs) · [Project commands](../crates/arcana-cli/tests/projects.rs) |
| Terminal styling and redirected output | [CLI presentation](../crates/arcana-cli/tests/presentation.rs) |

For a focused run, select the package and integration test by name.

```sh
cargo test --locked -p arcana-semantics --test resolution
cargo test --locked -p arcana-computation
cargo test --locked -p arcana --test generated
cargo test --locked -p arcana --test collection --test budget
cargo test --locked -p arcana --test units
```

## Generated cases

The [resolution test](../crates/arcana-semantics/tests/generated.rs) finds
the smallest enclosing source interval declaring each name and compares
that result with the binding selected by the resolver.

The [capture test](../crates/arcana-computation/tests/captures.rs) nests
expressions inside different scopes and waiting operations.
It excludes source ranges discarded by literal branch selection, then
uses the remaining references to check the exact set of captured locals
and the bindings needed by each recursive body.
It checks the total for an action separately from the total for preparing
its arguments.
Compare `arcana inspect bound` and `arcana inspect computation` on the same
input to follow a reference through lowering.

The [runtime tests](../crates/arcana/tests/generated.rs) use ring lengths
and marker positions to predict which member determines a comparison.
The closure cases predict which calls share an Arcanum identity, the
origin of each handle and the demand paths to a shared failure.
They vary the first observation and visit members in both directions under
all three collection policies.
Each case also interrupts a demand, collects, observes a neighbor and
retries.
The interruption point is relative to the cost of the first demand on
that build.
These expectations can be reused across implementations with different
allocation counts and step costs.

Keep resource checks separate.
For example, the [tail recursion test](../crates/arcana/tests/collection.rs)
checks that collection runs during a long demand and bounds the number of
occupied slots without prescribing how many nodes each call allocates.
The [environment tests](../crates/arcana/src/heap/env/tests.rs) compare
extensions and projections with a `BTreeMap` of names to cell IDs.
After each collection, the surviving cells must be exactly the distinct
cells in that map.
Separate tests check the tree layout, sharing and weak indexes.

## Runtime measurements

The [runtime example](../crates/arcana/examples/runtime.rs) measures one
observation in a fresh evaluation and checks the result.
Build it once and run the same binary for each sample.

```sh
cargo build --release --locked -p arcana --example runtime
target/release/examples/runtime tail 100000
target/release/examples/runtime fold 100000
target/release/examples/runtime any 100000
target/release/examples/runtime string 100000
target/release/examples/runtime merge 8000
target/release/examples/runtime ring 1000
target/release/examples/runtime clique 100
target/release/examples/runtime stack 160000
target/release/examples/runtime join 160000
target/release/examples/runtime buffers 300
```

| Workload | Size | What to compare |
| --- | --- | --- |
| `tail`, `stack` | Recursive calls | A tail call and an addition pending at each return |
| `fold`, `any` | List elements | A sum and a search with no matching element |
| `string` | Unicode scalars | Search for an absent substring |
| `merge` | Fields per record | Merge two records without reading field values |
| `ring`, `clique` | Graph nodes | Identity lookups in sparse and dense graphs |
| `join` | Appends | Repeatedly append a singleton list |
| `buffers` | Conversions | Count the scalars in a 65,536-character string |

An optional third argument selects the collection policy.
Use `auto` (the default) or `disabled` for comparisons.
Use `stress` only with small inputs since it collects before every step.
Observation time includes loading demanded libraries and excludes checking
the entry.
Use an OS profiler for peak resident memory.
The interpreter counts allocations of logical objects, not their byte sizes.
To compare changes, alternate runs on the same platform with the same
build profile, inputs and collection policy.
Report medians and the revisions tested in the issue or pull request.
Distinguish peak process memory from [live heap slots](../crates/arcana/docs/collection.md#scheduling-and-measurement)
after an explicit collection.

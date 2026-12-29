# Arcana implementation

The [Rust library](../crates/arcana/README.md) evaluates source text or
a local file on demand.
The [CLI](../crates/arcana-cli/README.md) creates projects, formats source,
resolves references and runs tests.
Its `check` and `inspect` commands stop before evaluation.
[Writing Arcana tests](test-suites.md) covers suites, assertions and results.
[Local projects](projects.md) explains how a file finds its dependencies.
[Core](../library/core/README.md) provides value inspection, requirements,
functions and operations on collections, numbers and text.
The [standard library](../library/std/README.md) uses core to explore
Arcanum references and graphs in models such as
[Grey Sound Rescue](../examples/world/README.md).
[Two paths to Earth](../examples/dependencies/README.md) exercises sharing
across four projects.

The [language reference](../reference/README.md) defines program behavior.
[Architecture](architecture.md) follows an expression from source text
through both IRs to the values a consumer can observe.
See [Contributing](../CONTRIBUTING.md) for the pull request workflow and
[Testing](testing.md) for workspace checks, test selection and
[runtime measurements](testing.md#runtime-measurements).

## Workspace

| Crate | Responsibility |
| --- | --- |
| [`arcana-source`](../crates/arcana-source/README.md) | UTF-8 text, byte ranges and line positions |
| [`arcana-diagnostics`](../crates/arcana-diagnostics/README.md) | Diagnostics, notes and display |
| [`arcana-syntax`](../crates/arcana-syntax/README.md) | Tokens, operators and syntax trees |
| [`arcana-parser`](../crates/arcana-parser/README.md) | [Scanning and grouping expressions](../crates/arcana-parser/docs/parsing.md) |
| [`arcana-fmt`](../crates/arcana-fmt/README.md) | Single-unit source formatting and layout options |
| [`arcana-bound`](../crates/arcana-bound/README.md) | Bound IR with checked expressions and lexical bindings |
| [`arcana-semantics`](../crates/arcana-semantics/README.md) | [Static checks and lowering to Bound IR](../crates/arcana-semantics/docs/analysis.md) |
| [`arcana-computation`](../crates/arcana-computation/README.md) | [Lowering to Computation IR](../crates/arcana-computation/docs/lowering.md) with explicit demands and capture plans |
| [`arcana-resolver`](../crates/arcana-resolver/README.md) | File and native targets, named dependency lookup and canonical paths |
| [`arcana-project`](../crates/arcana-project/README.md) | Project discovery, manifests and toolchain libraries |
| [`arcana`](../crates/arcana/README.md) | [Loading source units](../crates/arcana/docs/source-units.md) and [evaluating on demand](../crates/arcana/docs/evaluation.md) |
| [`arcana-test`](../crates/arcana-test/README.md) | Suite selection, case discovery and Boolean test results |
| [`arcana-cli`](../crates/arcana-cli/README.md) | Project creation, lookup, formatting, inspection and test reporting |

Build the library API docs with `cargo doc --workspace --locked --no-deps`.
Open `target/doc/arcana/index.html` for the observation API.

## Current limits

- The CLI evaluates test suites and has no general-purpose interactive mode.
  The [route example](../crates/arcana/examples/route.rs) uses the Rust API.
- File loading uses the process's filesystem access and provides no sandbox
  or atomic snapshot.
- An evaluation retains compiled units and all reachable computations.
  [Garbage collection](../crates/arcana/docs/collection.md) reclaims
  unreachable computations between interpreter transitions.
  Ordinary demands can diverge.
  The optional work budget gives no hard time or memory bound.

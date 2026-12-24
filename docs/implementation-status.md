# Implementation status

The Rust library evaluates Arcana sources on demand.
The CLI provides inspection and static checks for a single unit.

```text
Input → SourceText → Parser → Ast → analyze → IR Unit
                                                  ↓
                                             Evaluation
                                                  ↓
                                           root handle → observe → View
```

## Frontend

The lexer scans Unicode identifiers, keywords, literals, operators,
punctuation and source references.
It skips whitespace and line comments and decodes single-line and multiline
strings.
Token ranges index the original UTF-8 input, including any leading signature.

The parser handles calls, field and index access, lambdas, conditionals,
scopes and source references.
It returns an `Ast` for one complete expression.
Syntax inspection preserves original spellings, grouping, duplicate names
and member order.

Static analysis checks the entire unit.
It compares names in NFC, rejects unbound names and detects duplicate
parameters, definitions and record fields.
Lowering starts after all static checks succeed.
The [IR](../crates/arcana-ir/README.md) records the binding of every lexical
reference and keeps the source locations of declarations and uses.
The syntax tree and IR share an immutable source buffer.
Either can outlive the caller's source handle.
The [architecture](architecture.md#from-syntax-to-ir) explains how resolution
and IR construction fit together.

## CLI

Use `--check` for diagnostics or `--emit ir` to inspect the checked unit.
Use `--emit tokens` or `--emit ast` to stop at syntax inspection.
All four modes accept a file or standard input.

Decoding, scanning and parsing stop at the first error.
After parsing succeeds, static analysis reports errors in source order and
identifies the first declaration or field for each duplicate.
A failed check produces no IR.
[Running the CLI](../crates/arcana-cli/README.md)

## Runtime and Rust library

The [library](../crates/arcana/README.md) accepts in-memory text or a local
entry file.
It returns a checked evaluation whose root and child handles can be observed
independently.
The evaluator distinguishes cyclic demand from productive recursion,
preserves Arcanum identities and shares successes and failures.
It supports all current expression forms, exact rational arithmetic,
closures and structural comparison of recursive collections.
Local file targets are resolved, checked and shared on demand.
Errors retain the original cause and can report cross-unit demand sites
and the member path of a failed structural comparison.

Run the [route example](../crates/arcana/examples/route.rs) to follow a
cycle using just the public observation interface.

```sh
cargo run --locked -p arcana --example route
```

The observation interface gives Rust callers access to primitive values,
members, Arcanum identities and payload handles.
Call functions and compose new expressions in Arcana source.
The [open questions](../reference/open-questions.md) include general
observation operations within the language.

The library retains storage for the lifetime of an evaluation.
Diverging programs can run indefinitely or exhaust memory.
File loading uses the process's filesystem access and provides no sandbox
or atomic snapshot.
The CLI has no execution or interactive mode.

## Workspace

| Crate | Responsibility |
| --- | --- |
| [`arcana-source`](../crates/arcana-source/README.md) | Shared UTF-8 text, byte ranges and position lookup |
| [`arcana-syntax`](../crates/arcana-syntax/README.md) | Tokens, operators, AST storage, views and traversal |
| [`arcana-parser`](../crates/arcana-parser/README.md) | Lexical scanning, string decoding and parsing |
| [`arcana-ir`](../crates/arcana-ir/README.md) | Expressions, bindings, source association and construction |
| [`arcana-semantics`](../crates/arcana-semantics/README.md) | Static checks, name resolution and lowering to IR |
| [`arcana-diagnostics`](../crates/arcana-diagnostics/README.md) | Diagnostics with related locations and display |
| [`arcana`](../crates/arcana/README.md) | Source loading, interpretation and observation through Rust |
| [`arcana-cli`](../crates/arcana-cli/README.md) | Input, output selection and reporting |

## Verification

On pushes and pull requests, [CI](../.github/workflows/ci.yml) runs the
workspace tests on Linux and macOS.
The Linux job runs all the checks below and verifies the output of the
route example.

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo test --workspace --locked --release
RUSTDOCFLAGS='-D warnings' cargo doc --workspace --locked --no-deps
```

Tests cover the frontend rules and the observations in the
[conformance examples](../reference/conformance/README.md).
The [library tests](../crates/arcana/tests/) exercise the public interface
with in-memory programs and real files.
They check sharing across observation orders, retained failures, recursive
comparisons, numeric precision, path aliases, cross-unit closures and
deeply nested demands.
The [generated runtime tests](../crates/arcana/tests/generated.rs) vary
cycle lengths and marker positions to predict the first observable result
of a comparison.
They also check which Arcanum identities a closure shares across calls as
the consumer changes its observation order.

The [generated resolution test](../crates/arcana-semantics/tests/generated.rs)
combines nested scopes and uses the smallest enclosing source interval
declaring each name as an independent check of the resolver.
[Expression tests](../crates/arcana-semantics/tests/expressions.rs) check
the IR roles, order and source locations of operands and declarations.
The [syntax](../crates/arcana-syntax/tests/storage.rs) and
[IR](../crates/arcana-ir/tests/builder.rs) construction tests also exercise
invalid inputs to the low-level APIs.

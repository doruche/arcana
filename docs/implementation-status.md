# Implementation status

The current frontend checks one source unit and produces a resolved program.

```text
Input bytes → SourceText → Parser (including lexer) → Ast → analyze → IR Unit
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
The [IR](../crates/arcana-ir/README.md) records the binding of every lexical
reference and keeps the source locations of declarations and uses.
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

## Remaining work

The frontend leaves source reference contents uninterpreted.
Target lookup, cross-unit sharing, execution and runtime observations are
pending.
The IR preserves integer digits without committing to a numeric range.
The [open questions](../reference/open-questions.md) describe the language
decisions that remain, including numeric behavior and source unit identity.

## Workspace

| Crate | Responsibility |
| --- | --- |
| [`arcana-source`](../crates/arcana-source/README.md) | UTF-8 validation, byte ranges, and line and column lookup |
| [`arcana-syntax`](../crates/arcana-syntax/README.md) | Token and AST storage, read-only views and traversal |
| [`arcana-parser`](../crates/arcana-parser/README.md) | Lexical scanning, string decoding and parsing |
| [`arcana-ir`](../crates/arcana-ir/README.md) | Expressions, bindings, source association and construction |
| [`arcana-semantics`](../crates/arcana-semantics/README.md) | Static checks, name resolution and lowering to IR |
| [`arcana-diagnostics`](../crates/arcana-diagnostics/README.md) | Diagnostics with related locations and display |
| [`arcana-cli`](../crates/arcana-cli/README.md) | Input, output selection and reporting |

## Verification

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
```

Tests cover the frontend rules and static validity of the
[conformance examples](../reference/conformance/README.md).
The runtime examples currently test only that the frontend accepts their
source units.

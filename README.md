# Arcana

Arcana is a lazy, dynamically typed expression language for semantic modeling
and computation.

Run the [Arcana suites](docs/test-suites.md) and the
[Rust library](crates/arcana/README.md) example from the workspace root.

```sh
cargo run --quiet --locked --bin arcana -- test
cargo run --quiet --locked --bin arcana -- test --filter route.harbor
cargo run --quiet --locked --bin arcana -- test --filter world.dispatch
cargo run --quiet --locked -p arcana --example route
```

The [core library](library/core/README.md) supplies functions for inspecting
values, composing functions and working with lists, records, numbers and
strings.
Import the entry record or a single module without declaring a dependency.

```arcana
core.list.map([null, arcanum (1 / 0), { x: 42 }], core.type)
where { core = <core/main.arc> }
```

This expression yields `["null", "arcanum", "record"]`.
`core.type` recognizes the [Arcanum](reference/dynamic-semantics.md#arcanums)
without evaluating its payload, `1 / 0`.

The [standard library](library/std/README.md) finds references in an
Arcanum's payload and searches graphs by identity.
The [rescue station model](examples/world/README.md) uses both to check
crew assignments and plan routes for boats with different ranges.

[Language reference](reference/README.md) ·
[Local projects](docs/projects.md) ·
[CLI](crates/arcana-cli/README.md) ·
[Implementation](docs/README.md) ·
[Contributing](CONTRIBUTING.md)

Licensed under [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), at your
option.

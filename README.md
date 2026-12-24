# Arcana

Arcana is a lazy, dynamically typed expression language for semantic modeling
and computation.

Run the [Arcana suites](docs/test-suites.md) and the
[Rust library](crates/arcana/README.md) example from the workspace root.

```sh
cargo run --quiet --locked --bin arcana -- test
cargo run --quiet --locked --bin arcana -- test --filter route.harbor
cargo run --quiet --locked -p arcana --example route
```

[Language reference](reference/README.md) ·
[Local projects](docs/projects.md) ·
[CLI](crates/arcana-cli/README.md) ·
[Implementation](docs/README.md) ·
[Contributing](CONTRIBUTING.md)

Licensed under [MIT](LICENSE-MIT) or [Apache 2.0](LICENSE-APACHE), at your
option.

# Arcana

Arcana is a lazy, dynamically typed expression language for semantic modeling
and computation.

Use the [Rust library](crates/arcana/README.md) to evaluate source text or a
local file and choose which parts of its result to observe.
The [route example](crates/arcana/examples/route.rs) follows two linked
Arcanums and stops when it sees the first identity again.

```sh
cargo run --quiet --locked -p arcana --example route
```

Use the CLI to check a single unit with `--check` or inspect a frontend
representation.
For example, inspect how a forward reference reaches its definition.

```sh
printf 'x where { x = y, y = 42 }' | cargo run --quiet --locked --bin arcana -- --emit ir -
```

- [Language reference](reference/README.md)
- [Command-line tools](crates/arcana-cli/README.md)
- [Toolchain architecture](docs/architecture.md)
- [Implementation status](docs/implementation-status.md)

## License

You may use Arcana under either of the following licenses, at your option.

- [MIT License](LICENSE-MIT)
- [Apache License, Version 2.0](LICENSE-APACHE)

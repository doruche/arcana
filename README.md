# Arcana

Arcana is a lazy, dynamically typed expression language for semantic modeling
and computation.

The current frontend checks one source unit and can show the resolved
program.
For example, inspect how a forward reference reaches its definition.

```sh
printf 'x where { x = y, y = 42 }' | cargo run --quiet --locked --bin arcana -- --emit ir -
```

Use `--check` for diagnostics alone.
Evaluation and loading other units are still pending.

- [Language reference](reference/README.md)
- [Command-line tools](crates/arcana-cli/README.md)
- [Toolchain architecture](docs/architecture.md)
- [Implementation status](docs/implementation-status.md)

## License

You may use Arcana under either of the following licenses, at your option.

- [MIT License](LICENSE-MIT)
- [Apache License, Version 2.0](LICENSE-APACHE)

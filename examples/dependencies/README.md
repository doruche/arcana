# Two paths to Earth

Does the Moon orbit the planet where Mount Everest stands?
The [application](app/main.arc) compares [Everest's planet](geography/main.arc)
with [the body the Moon orbits](astronomy/main.arc).

Each library names its own dependency.
[Geography](geography/arcana.toml) calls it `world` and
[astronomy](astronomy/arcana.toml) calls it `catalog`.
The [application manifest](app/arcana.toml) lists only the two libraries.

Run these commands from the workspace root.
Both print the canonical path of [the same source unit](world/earth.arc).

```sh
cargo run --quiet --locked --bin arcana -- resolve \
  --from examples/dependencies/geography/main.arc '<world/earth.arc>'
cargo run --quiet --locked --bin arcana -- resolve \
  --from examples/dependencies/astronomy/main.arc '<catalog/earth.arc>'
```

During one evaluation the libraries share the Arcanum constructed by
`earth.arc`, so the comparison returns `true`.
Run the application's [Arcana suite](app/tests/main.arc) from the workspace
root to check that result, read the planet's name and compare it with a
separate construction.

```sh
cargo run --quiet --locked --bin arcana -- test examples/dependencies/app/tests/main.arc
```

The following Rust test checks the same application independently.

```sh
cargo test --locked -p arcana --test units project_diamond
```

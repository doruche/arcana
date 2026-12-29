# Local projects

A project gives its source files a shared set of dependency names.
The directory containing `arcana.toml` is the project root.
Files in a subdirectory use the same manifest until a nearer one takes
over.
A source file can also stand alone.

## Start a project

Use `arcana new demo` to create a fresh directory with a model and
[its first test](test-suites.md).
Use `arcana init` to add only the manifest.

With the [CLI](../crates/arcana-cli/README.md) on your path, create two
neighboring projects from the same directory.

```sh
arcana init app
arcana init world
```

Each command creates an `arcana.toml` with an empty dependency table.
Running `arcana init` inside an existing directory leaves source files
alone and refuses to overwrite a manifest.
An empty file also marks a project boundary.

Write one expression in `world/earth.arc`.

```arcana
arcanum { name: "Earth" }
```

In `app/arcana.toml`, give the other project a local name.

```toml
[dependencies]
planets = { path = "../world" }
```

Now `app/main.arc` can refer to that file.

```arcana
(decipher <planets/earth.arc>).name
```

Run both commands from the directory containing `app/` and `world/`.

```sh
arcana check app/main.arc
arcana resolve --from app/main.arc '<planets/earth.arc>'
```

The first checks the application without opening its dependencies.
The second prints the canonical path to `world/earth.arc` without reading
its contents.
The [Rust API](../crates/arcana/README.md#files-and-lifetime) can evaluate
the application and observe the string `"Earth"`.

The names `main.arc` and `earth.arc` are choices made by the authors.
Any source file can serve as an entry.
A library can group values into a record or expose individual files.
File references always include the desired file name.

## Formatting settings

The manifest is a UTF-8 TOML document.
Its optional top-level tables are `dependencies` and `fmt`.
A project can override either of the following defaults.

```toml
[fmt]
line_width = 100
indent_width = 4
```

`line_width` sets the target in display columns (1 to 65535).
`indent_width` sets the number of spaces per level (1 to 255).
[Formatting](../crates/arcana-cli/README.md#formatting-source) uses only the
nearest manifest for each file.
Nested projects start with the toolchain defaults.
Command-line options override the corresponding settings.

All manifest readers require valid TOML and known top-level keys.
Only formatting checks the contents of `fmt`.
Formatting skips validation of `dependencies`.

## How names are resolved

In the `dependencies` table each key declares one local name.
Each declaration has one field, a nonempty string `path` without NUL.
An absolute path is used directly.
Resolve a relative path from the directory containing the declaring
manifest, even for references in deeply nested source files.
The destination must itself contain a regular `arcana.toml` file.

Names must be [Arcana identifiers](../reference/lexical.md#identifiers),
excluding keywords, and unique after NFC normalization.
Quote names like `"城市"` when TOML requires it.
A name belongs to the declaring project.
Other projects may use it for a different directory, or use a different
name for the same directory.

Lookup starts in the referring unit's canonical base directory.
For files this is the directory containing the canonical file.
An embedder can also supply this directory for in-memory source.
The nearest manifest supplies the entire local dependency table.
A missing declaration or a broken manifest ends that lookup.
Dependencies of other projects remain local to those projects.
This also applies when an explicit file path crosses a project boundary.

The toolchain supplies `core`, `std` and `test` even without a manifest.
These names are reserved in dependency declarations.
File references and these three names bypass the referring manifest.
Looking up a locally declared name validates all declarations in that manifest,
then locates only the requested dependency.
Its own manifest must exist but need only be read when a lookup needs
its declarations.
A missing target of an unused dependency therefore has no effect.

The written path and the final canonical file of a named file reference must
both stay within the dependency root.
Intermediate symbolic links can still lead outside it.
Explicit paths such as `<../world/earth.arc>` can still reach files
outside the current project.
Only load trusted inputs.
See the [source unit rules](../reference/source-units.md) and
[Two paths to Earth](../examples/dependencies/README.md) for sharing
across file paths and aliases.

## Native units in core

The toolchain gives [core](../library/core/main.arc) a private dependency
named `native`.
Each reference such as `<native/type>` selects a runtime function by exact
name, with no source file to open.
Applications access this function through `<core/main.arc>.type`.

The resolver grants this dependency when the nearest manifest is in the
configured core project's canonical directory.
The check needs only the manifest's location.
A nested project has its own manifest and receives no such dependency.
Other projects can declare an ordinary local dependency named `native`.

## Toolchain layout

The development build uses [library/](../library/) in this workspace.
To stage a toolchain, place the executable in `bin/` and copy the
contents of `library/` to `lib/arcana/` under the same prefix.

```text
bin/arcana
lib/arcana/core/arcana.toml
lib/arcana/core/main.arc
lib/arcana/std/arcana.toml
lib/arcana/std/main.arc
lib/arcana/test/arcana.toml
lib/arcana/test/main.arc
```

The layout above lists the manifests and main entries.
Copy each library's other source files alongside them so relative references
keep working.
From the installation prefix, `bin/arcana test lib/arcana/core/tests/main.arc`
checks that the installed core project can load its native functions.
Use the [workspace commands](testing.md#arcana-suites) to test a checkout.
The [core](../library/core/main.arc) and [standard](../library/std/main.arc)
libraries expose their modules through records.
The [test library](../library/test/main.arc) provides `assert` and `equal`
through `<test/main.arc>`.
An embedding application can select another library directory through
[`Projects::new`](../crates/arcana-project/README.md).

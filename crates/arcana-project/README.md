# arcana-project

Use `init` to create a project or add an `arcana.toml` to an existing
directory.
Creation preserves existing files and returns an
`arcana_diagnostics::FileError` if a filesystem operation fails.
An empty manifest defines a project with no local dependencies.
For example, the following manifest in `app/` makes
`<geo/cities.arc>` refer to `geography/cities.arc` next to `app/`.

```toml
[dependencies]
geo = { path = "../geography" }
```

Dependency names are local to the declaring project.
Each name must be an Arcana identifier, unique after NFC normalization.
The toolchain supplies `core`, `std` and `test` even outside a project and
reserves these names.
Each declaration is a table containing only a nonempty `path` string
without NUL.
An absolute path identifies its own location.
Relative paths start at the declaring manifest's directory.
The target directory must have its own `arcana.toml`.

## Formatting settings

`Projects::nearest_root` locates a project without parsing its manifest.
`FormatSettings::read` reads the optional `[fmt]` table at that root.
It returns only the specified overrides for `line_width` and `indent_width`.
An omitted field stays unset even if an enclosing project supplies it.

Formatting and dependency lookup both require valid TOML and reject unknown
top-level keys.
Each checks only the contents of its own table, so a wrong indentation
setting cannot block dependency lookup and a malformed dependency declaration
cannot block formatting.

## Finding a project

`Projects` supplies local dependencies to `arcana_resolver::Resolver`.
Use `Projects::default()` to locate the toolchain libraries or pass a
directory containing `core/`, `std/` and `test/` to `Projects::new`.
For a declared name, discovery starts in the unit's canonical base
directory and stops at the nearest `arcana.toml`.
An invalid manifest or an undeclared name there ends the lookup.
Projects can be nested, and a source reached through a symbolic link uses
the project at its destination.

Only units whose nearest project is the configured toolchain's canonical
`core` directory receive the private `native` dependency.
`Dependencies::dependency` selects the runtime's native units for this name.
The check uses the location of the nearest manifest, leaving its declarations
unread.
Other projects, including nested projects inside `core`, can declare a
regular file dependency named `native`.

```rust,no_run
use std::path::Path;
use arcana_project::Projects;
use arcana_resolver::Resolver;

let mut resolver = Resolver::new(Projects::default());
let entry = resolver.file(Path::new("app/main.arc"))?;
let target = resolver.resolve(entry.parent().unwrap(), "geo/cities.arc")?;
# Ok::<(), Box<dyn std::error::Error>>(())
```

File references and the names `core`, `std` and `test` skip the referring
project's manifest.
Resolving a declared name checks the whole referring manifest and looks
up only the requested target.
Looking for the target's manifest establishes its presence.
Its contents are read when a lookup needs that project's declarations.
Each environment retains the first results of discovery, manifest reads
and path lookups, including failures.
Create a fresh environment after editing a project.

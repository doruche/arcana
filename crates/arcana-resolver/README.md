# arcana-resolver

Resolve a source reference to the canonical path of a local regular file.
The resolver checks the path and leaves the file's contents unread.
Use a fresh resolver for each evaluation.

`Resolver::default()` supports explicit relative and absolute file paths.
Use `Resolver::new(provider)` to add named dependencies.
A provider implements `Dependencies` and supplies canonical directories.
The `arcana-project` crate provides the toolchain's implementation.
An embedding application can supply its own without reading a manifest.

```rust,no_run
use std::path::{Path, PathBuf};
use arcana_resolver::{Dependencies, Error, Resolver};

struct LocalLibrary(PathBuf);

impl Dependencies for LocalLibrary {
    fn root(&mut self, _directory: &Path, name: &str) -> Result<PathBuf, Error> {
        match name {
            "geo" => Ok(self.0.clone()),
            _ => Err(Error::Dependency(format!("unknown dependency '{name}'"))),
        }
    }
}

let geo = Path::new("geography").canonicalize()?;
let mut resolver = Resolver::new(LocalLibrary(geo));
let origin = Path::new("app").canonicalize()?;
let target = resolver.resolve(&origin, "geo/cities.arc")?;
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Lookups

Use `file` for entry paths.
Use `resolve` with the canonical directory of the referring file and the
exact text **inside** the angle brackets.

| Content | Location |
| --- | --- |
| `./cities.arc` | Sibling of the referring file |
| `../cities.arc` | Parent of the referring directory |
| `/data/cities.arc` | Native absolute path on Unix |
| `geo/cities.arc` | Relative to the root returned for `geo` |

There is no implicit extension or entry file.
A bare `cities.arc` is invalid.
The first slash in a named reference separates an Arcana identifier from
a nonempty relative path.
Only the identifier is normalized to NFC.
A dependency path cannot ascend above its root or resolve outside it
through a symbolic link.
File references can reach any regular file the process can access.

The resolver remembers the first lookup of each requested path spelling,
including failures.
Two different spellings can identify the same canonical file.
The caller can use that path to share a single checked unit across aliases.

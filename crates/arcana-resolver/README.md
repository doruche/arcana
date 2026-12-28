# arcana-resolver

Resolve a source reference to a `Target`.
`Target::File` holds the canonical path of a regular file.
The resolver checks that path and leaves the file's contents unread.
`Target::Native` identifies one function supplied by the runtime.
Use a fresh resolver for each evaluation.

`Resolver::default()` supports explicit relative and absolute file paths.
Use `Resolver::new(provider)` to add named dependencies.
A provider implements `Dependencies::dependency` to supply a canonical
directory or the native namespace for each requested name.
The `arcana-project` crate provides the toolchain's implementation.
An embedding application can supply its own without reading a manifest.

```rust,no_run
use std::path::{Path, PathBuf};
use arcana_resolver::{Dependencies, Dependency, Error, Resolver, Target};

struct LocalLibrary(PathBuf);

impl Dependencies for LocalLibrary {
    fn dependency(&mut self, _directory: &Path, name: &str) -> Result<Dependency, Error> {
        match name {
            "geo" => Ok(Dependency::Directory(self.0.clone())),
            _ => Err(Error::Dependency(format!("unknown dependency '{name}'"))),
        }
    }
}

let geo = Path::new("geography").canonicalize()?;
let mut resolver = Resolver::new(LocalLibrary(geo));
let origin = Path::new("app").canonicalize()?;
let target = resolver.resolve(&origin, "geo/cities.arc")?;
assert!(matches!(target, Target::File(_)));
# Ok::<(), Box<dyn std::error::Error>>(())
```

## Lookups

Use `file` for entry paths.
On failure it returns an `arcana_diagnostics::FileError` with the requested
spelling and the original I/O error.
Use `resolve` with the referring unit’s canonical base directory and the
exact text **inside** the angle brackets.
Resolution can also fail on a malformed reference or dependency lookup.
It wraps filesystem failures in `Error::Io`.

| Content | Location |
| --- | --- |
| `./cities.arc` | File in the base directory |
| `../cities.arc` | Parent of the referring directory |
| `/data/cities.arc` | Native absolute path on Unix |
| `geo/cities.arc` | Relative to the root returned for `geo` |

There is no implicit extension or entry file.
A bare `cities.arc` is invalid.
The first slash in a named reference separates an Arcana identifier from
a nonempty relative path.
Only the identifier is normalized to NFC.
The written path cannot ascend above the dependency root.
The final canonical file must stay within that root, though intermediate
symbolic links can lead outside it.
Explicit file references can reach any regular file the process can access.

The resolver remembers the first lookup of each requested path spelling,
including failures.
Two different spellings can identify the same canonical file.
The caller can use that path to share a single checked unit across aliases.

## Native units

A provider can return `Dependency::Native` for a particular name and
referring directory.
The resolver then matches the entire suffix against `Native::path` without
consulting the filesystem.
For example, the toolchain makes `native/type` available in the core library.
An unknown suffix, extra slash or dot component fails with
`Error::InvalidReference`.
File-only providers can return `Dependency::Directory` for any name,
including `native`.

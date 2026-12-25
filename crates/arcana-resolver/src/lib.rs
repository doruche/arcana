#![doc = include_str!("../README.md")]

mod error;
mod native;

use std::borrow::Cow;
use std::collections::HashMap;
use std::ffi::OsString;
use std::io;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use arcana_syntax::identifier;

pub use error::Error;
pub use native::Native;

/// A unit identified without reading or evaluating its source.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum Target {
    /// A regular file at its canonical path.
    File(Arc<Path>),
    /// A function supplied by the runtime.
    Native(Native),
}

/// The namespace exported under a dependency name.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Dependency {
    /// A canonical directory on the local filesystem.
    Directory(PathBuf),
    /// The runtime's fixed set of native units.
    Native,
}

/// The dependencies available to each referring unit.
/// A provider should give stable answers, including failures, for its lifetime.
pub trait Dependencies: Send + Sync {
    /// Look up an NFC name from a canonical referring directory.
    /// A file dependency must supply a canonical directory as its root.
    fn dependency(&mut self, directory: &Path, name: &str) -> Result<Dependency, Error>;
}

/// Validate a dependency name and return its NFC lookup key.
/// Keywords are not identifiers.
pub fn dependency_name(name: &str) -> Option<Cow<'_, str>> {
    identifier::is_identifier(name).then(|| identifier::normalize(name))
}

/// Unit lookups and cached file requests within one evaluation.
#[derive(Default)]
pub struct Resolver {
    dependencies: Option<Box<dyn Dependencies>>,
    requests: HashMap<OsString, Result<Arc<Path>, Arc<io::Error>>>,
}

impl Resolver {
    /// Supply the named dependencies visible to this resolver.
    pub fn new(dependencies: impl Dependencies + 'static) -> Self {
        Self {
            dependencies: Some(Box::new(dependencies)),
            requests: HashMap::new(),
        }
    }

    /// Check a regular file and return its canonical path without reading it.
    /// Use this for an entry path, which is never a dependency reference.
    pub fn file(&mut self, path: &Path) -> Result<Arc<Path>, Arc<io::Error>> {
        // Paths compare equal despite trailing slashes and some dot components.
        // Avoid turning a previous lookup of "a" into a success for "a/".
        self.requests
            .entry(path.as_os_str().to_owned())
            .or_insert_with(|| canonical_file(path).map_err(Arc::new))
            .clone()
    }

    fn locate(&mut self, path: PathBuf) -> Result<Arc<Path>, Error> {
        self.file(&path).map_err(|error| Error::io(path, error))
    }

    /// Resolve the exact contents between the brackets from a canonical
    /// directory. Resolving a file leaves its contents unread.
    pub fn resolve(&mut self, directory: &Path, content: &str) -> Result<Target, Error> {
        if content.is_empty() || content.contains(['\0', '>']) {
            return Err(Error::InvalidReference(
                "expected a nonempty source reference without NUL or '>'".into(),
            ));
        }
        let path = Path::new(content);
        if path.is_absolute()
            || matches!(
                path.components().next(),
                Some(Component::CurDir | Component::ParentDir)
            )
        {
            return self.locate(directory.join(path)).map(Target::File);
        }
        let Some((name, suffix)) = content.split_once('/') else {
            return Err(Error::InvalidReference(format!(
                "expected 'name/path' for a dependency or './{content}' for a local file"
            )));
        };
        let name = dependency_name(name)
            .ok_or_else(|| Error::InvalidReference(format!("invalid dependency name '{name}'")))?;
        validate_suffix(Path::new(suffix))?;
        let Some(dependencies) = &mut self.dependencies else {
            return Err(Error::Dependency(format!(
                "no dependency provider for '{name}'"
            )));
        };
        let Dependency::Directory(root) = dependencies.dependency(directory, &name)? else {
            return Native::lookup(suffix).map(Target::Native).ok_or_else(|| {
                Error::InvalidReference(format!("unknown native unit '<{content}>'"))
            });
        };
        let target = self.locate(root.join(suffix))?;
        if !target.starts_with(&root) {
            return Err(Error::InvalidReference(format!(
                "target '{}' resolves outside dependency '{name}'",
                target.display()
            )));
        }
        Ok(Target::File(target))
    }
}

fn validate_suffix(path: &Path) -> Result<(), Error> {
    let mut depth = 0usize;
    for component in path.components() {
        match component {
            Component::Normal(_) => depth += 1,
            Component::CurDir => (),
            Component::ParentDir if depth > 0 => depth -= 1,
            _ => {
                return Err(Error::InvalidReference(
                    "expected a relative path within the dependency root".into(),
                ));
            },
        }
    }
    if path.as_os_str().is_empty() {
        return Err(Error::InvalidReference(
            "expected a path after the dependency name".into(),
        ));
    }
    Ok(())
}

fn canonical_file(path: &Path) -> io::Result<Arc<Path>> {
    // Canonicalization alone can discard a directory requirement such as "a/.".
    let metadata = path.metadata()?;
    if !metadata.is_file() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "expected a regular file",
        ));
    }
    path.canonicalize().map(Into::into)
}

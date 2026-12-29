#![doc = include_str!("../README.md")]

mod manifest;
mod toolchain;

use std::collections::HashMap;
use std::ffi::OsString;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

use arcana_diagnostics::FileError;
use arcana_resolver::{Dependencies, Dependency, Error};

pub use manifest::{FormatSettings, Project};
pub use toolchain::library_root;

const MANIFEST: &str = "arcana.toml";

/// The new project boundary and any boundary that previously enclosed it.
#[derive(Debug)]
pub struct Initialized {
    /// Absolute path of the newly created `arcana.toml`.
    pub manifest: PathBuf,
    /// Path of the nearest enclosing `arcana.toml`, if any.
    pub parent: Option<PathBuf>,
}

/// Create missing directories and an empty dependency table.
/// Existing files, including an existing manifest, are never overwritten.
pub fn init(directory: &Path) -> Result<Initialized, FileError> {
    fs::create_dir_all(directory).map_err(|error| FileError::new(directory, error))?;
    let root = canonical_directory(directory)?;
    let manifest = root.join(MANIFEST);
    let mut parent = None;
    for ancestor in root.ancestors().skip(1) {
        if has_manifest(ancestor)? {
            parent = Some(ancestor.join(MANIFEST));
            break;
        }
    }
    File::create_new(&manifest)
        .and_then(|mut file| file.write_all(b"[dependencies]\n"))
        .map_err(|error| FileError::new(&manifest, error))?;
    Ok(Initialized { manifest, parent })
}

/// A local dependency environment for one evaluation.
/// Project discovery, manifest reads and dependency lookups are lazy.
/// Start a fresh environment to pick up changes, including repairs to failures.
pub struct Projects {
    libraries: PathBuf,
    boundaries: HashMap<PathBuf, Result<bool, FileError>>,
    loaded: HashMap<PathBuf, Result<Project, Error>>,
    targets: HashMap<OsString, Result<PathBuf, FileError>>,
}

impl Default for Projects {
    /// Use the libraries of the current toolchain.
    fn default() -> Self {
        Self::new(library_root())
    }
}

impl Projects {
    /// Supply the directory containing the `core`, `std` and `test` projects.
    pub fn new(library_root: impl Into<PathBuf>) -> Self {
        Self {
            libraries: library_root.into(),
            boundaries: HashMap::new(),
            loaded: HashMap::new(),
            targets: HashMap::new(),
        }
    }

    /// Check for a regular manifest at a canonical directory without reading it.
    pub fn is_root(&mut self, directory: &Path) -> Result<bool, FileError> {
        self.boundaries
            .entry(directory.to_owned())
            .or_insert_with(|| has_manifest(directory))
            .clone()
    }

    /// Find the nearest project at or above a canonical directory.
    /// This checks project boundaries without parsing any manifest.
    pub fn nearest_root<'a>(&mut self, directory: &'a Path) -> Result<Option<&'a Path>, FileError> {
        for root in directory.ancestors() {
            if self.is_root(root)? {
                return Ok(Some(root));
            }
        }
        Ok(None)
    }

    /// Find and read the nearest project starting at a canonical directory.
    /// An invalid manifest stops the search and produces an error.
    pub fn discover(&mut self, directory: &Path) -> Result<Option<&Project>, Error> {
        let Some(root) = self.nearest_root(directory)? else {
            return Ok(None);
        };
        self.loaded
            .entry(root.to_owned())
            .or_insert_with(|| Project::read(root))
            .as_ref()
            .map(Some)
            .map_err(Clone::clone)
    }

    fn directory(&mut self, directory: &Path, name: &str) -> Result<PathBuf, Error> {
        let path = if toolchain::provides(name) {
            self.libraries.join(name)
        } else {
            let project = self.discover(directory)?.ok_or_else(|| {
                Error::Dependency(format!(
                    "no {MANIFEST} found for dependency '{name}' from '{}'",
                    directory.display()
                ))
            })?;
            let path = project.dependencies.get(name).ok_or_else(|| {
                Error::Dependency(format!(
                    "undeclared dependency '{name}' in '{}'",
                    project.root.join(MANIFEST).display()
                ))
            })?;
            project.root.join(path)
        };
        // Preserve the declared spelling for failures without a canonical root.
        let root = self
            .targets
            .entry(path.as_os_str().to_owned())
            .or_insert_with(|| canonical_directory(&path))
            .clone()?;
        if !self.is_root(&root)? {
            return Err(Error::Dependency(format!(
                "expected dependency '{name}' to contain '{}'",
                root.join(MANIFEST).display()
            )));
        }
        Ok(root)
    }
}

impl Dependencies for Projects {
    fn dependency(&mut self, directory: &Path, name: &str) -> Result<Dependency, Error> {
        // A missing toolchain must not interfere with an unrelated project's
        // own file dependency named 'native'.
        if name == "native"
            && let Some(root) = self.nearest_root(directory)?
            && self
                .directory(directory, "core")
                .is_ok_and(|core| core == root)
        {
            return Ok(Dependency::Native);
        }
        self.directory(directory, name).map(Dependency::Directory)
    }
}

fn canonical_directory(path: &Path) -> Result<PathBuf, FileError> {
    // Some platforms canonicalize "regular-file/.." to a directory even
    // though walking the original spelling would fail.
    let metadata = path
        .metadata()
        .map_err(|error| FileError::new(path, error))?;
    if !metadata.is_dir() {
        return Err(FileError::new(
            path,
            io::Error::new(io::ErrorKind::InvalidInput, "expected a project directory"),
        ));
    }
    path.canonicalize()
        .map_err(|error| FileError::new(path, error))
}

fn has_manifest(directory: &Path) -> Result<bool, FileError> {
    let path = directory.join(MANIFEST);
    // A dangling symlink is an invalid boundary. Falling back to an ancestor
    // would give the source a different project's dependencies.
    let metadata = match path.symlink_metadata() {
        Ok(link) if link.is_symlink() => path
            .metadata()
            .map_err(|error| FileError::new(&path, error))?,
        Ok(metadata) => metadata,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(error) => return Err(FileError::new(path, error)),
    };
    if !metadata.is_file() {
        return Err(FileError::new(
            path,
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "expected a regular manifest file",
            ),
        ));
    }
    Ok(true)
}

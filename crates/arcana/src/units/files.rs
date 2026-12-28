//! Only file targets need loading. Check each canonical file once, even
//! if several independent references or aliases reach it.

use std::fs;
use std::io;
use std::path::Path;
use std::sync::Arc;

use arcana_diagnostics::{Diagnostic, FileError};
use arcana_resolver::{Error as ResolveError, Target};
use arcana_source::{SourceText, TextRange};

use super::{Input, Site, UnitId, Units};
use crate::{Error, ErrorKind};

impl Units {
    pub fn memory_in(&mut self, text: SourceText, directory: &Path) -> Result<UnitId, Error> {
        // Check the original spelling first. Canonicalization alone can
        // accept a path traversing a regular file, such as "file/..".
        let io_error = |error| Error::from(FileError::new(directory, error));
        if !directory.metadata().map_err(io_error)?.is_dir() {
            return Err(io_error(io::Error::new(
                io::ErrorKind::NotADirectory,
                "expected a directory for source references",
            )));
        }
        let base = directory.canonicalize().map_err(io_error)?;
        self.register(Input::Memory(Some(base)), text)
    }

    pub fn file(&mut self, key: Arc<Path>) -> Result<UnitId, Error> {
        if let Some(result) = self.checked.get(&key) {
            return result.clone();
        }
        let result = read(&key).and_then(|text| self.register(Input::File(key.clone()), text));
        self.checked.insert(key, result.clone());
        result
    }

    pub fn resolve(&mut self, site: Site, contents: TextRange) -> Result<Target, Error> {
        let source = &self.loaded[site.unit.0];
        let Some(directory) = source.input.directory() else {
            return Err(self.error(
                site,
                ErrorKind::InvalidReference,
                "a source reference requires a file entry or a base directory",
            ));
        };
        let content = source.code.text(&contents);
        self.resolver.resolve(directory, content).map_err(|error| {
            // Only failures located outside the referring unit need an
            // additional note pointing back to the reference.
            let cause = match error {
                ResolveError::InvalidReference(message) => {
                    return self.error(site, ErrorKind::InvalidReference, message);
                },
                ResolveError::Dependency(message) => {
                    return self.error(site, ErrorKind::Dependency, message);
                },
                ResolveError::Io(error) => error.into(),
                ResolveError::Manifest {
                    path,
                    text,
                    diagnostic,
                } => Error::source_error(
                    ErrorKind::Manifest,
                    Some(path.into()),
                    text.as_ref(),
                    vec![diagnostic],
                ),
            };
            self.context(cause, site, "referenced here")
        })
    }
}

fn read(path: &Arc<Path>) -> Result<SourceText, Error> {
    let bytes = fs::read(path).map_err(|error| FileError::new(path.as_ref(), error))?;
    SourceText::from_bytes(bytes).map_err(|error| {
        Error::source_error(
            ErrorKind::Decode,
            Some(path.clone()),
            None,
            vec![Diagnostic::invalid_utf8(&error)],
        )
    })
}

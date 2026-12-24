//! Only file targets need loading. Check each canonical file once, even
//! if several independent references or aliases reach it.

use std::fs;
use std::path::Path;
use std::sync::Arc;

use arcana_diagnostics::Diagnostic;
use arcana_resolver::{Error as ResolveError, Target};
use arcana_source::{SourceText, TextRange};

use super::{Site, UnitId, Units};
use crate::{Error, ErrorKind};

impl Units {
    pub fn file(&mut self, key: Arc<Path>) -> Result<UnitId, Error> {
        if let Some(result) = self.checked.get(&key) {
            return result.clone();
        }
        let result = read(&key).and_then(|text| self.register(Some(key.clone()), text));
        self.checked.insert(key, result.clone());
        result
    }

    pub fn resolve(&mut self, site: Site, contents: TextRange) -> Result<Target, Error> {
        let source = &self.loaded[site.unit.0];
        let Some(directory) = source.path.as_deref().and_then(Path::parent) else {
            return Err(self.error(
                site,
                ErrorKind::InvalidReference,
                "a source reference requires a file entry",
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
                ResolveError::Io { path, error } => Error::io(&path, error),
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
    let bytes = fs::read(path).map_err(|error| Error::io(path, error))?;
    SourceText::from_bytes(bytes).map_err(|error| {
        Error::source_error(
            ErrorKind::Decode,
            Some(path.clone()),
            None,
            vec![Diagnostic::invalid_utf8(&error)],
        )
    })
}

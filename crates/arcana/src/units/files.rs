//! Local files are identified by canonical path. Cache a failed lookup only
//! under the original spelling, since it has no canonical target.

use std::collections::HashMap;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use arcana_diagnostics::Diagnostic;
use arcana_source::{SourceText, TextRange};

use super::{Site, UnitId, Units};
use crate::{Error, ErrorKind};

#[derive(Default)]
pub(super) struct Files {
    requests: HashMap<OsString, Result<Arc<Path>, Error>>,
    checked: HashMap<Arc<Path>, Result<UnitId, Error>>,
}

impl Units {
    pub fn file(&mut self, path: &Path) -> Result<UnitId, Error> {
        // OsString preserves differences such as a trailing directory separator.
        let key = self
            .files
            .requests
            .entry(path.as_os_str().to_owned())
            .or_insert_with(|| resolve(path))
            .clone()?;
        if let Some(result) = self.files.checked.get(&key) {
            return result.clone();
        }
        let result = read(&key).and_then(|text| self.register(Some(key.clone()), text));
        self.files.checked.insert(key, result.clone());
        result
    }

    pub fn reference_path(&self, site: Site, contents: &TextRange) -> Result<PathBuf, Error> {
        let source = &self.loaded[site.unit.0];
        let content = source.code.text(contents);
        if content.is_empty() || content.contains('\0') {
            return Err(self.error(
                site,
                ErrorKind::InvalidReference,
                "expected a nonempty path without NUL",
            ));
        }
        let Some(directory) = source.path.as_deref().and_then(Path::parent) else {
            return Err(self.error(
                site,
                ErrorKind::InvalidReference,
                "a source reference requires a file entry",
            ));
        };
        Ok(directory.join(content))
    }
}

fn resolve(path: &Path) -> Result<Arc<Path>, Error> {
    // Validate the original request first. On some platforms canonicalizing
    // "file/." can discard a directory requirement and succeed for a file.
    let metadata = fs::metadata(path).map_err(|error| Error::io(path, error))?;
    if !metadata.is_file() {
        return Err(Error::io(
            path,
            io::Error::new(io::ErrorKind::InvalidInput, "expected a regular file"),
        ));
    }
    path.canonicalize()
        .map(Into::into)
        .map_err(|error| Error::io(path, error))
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

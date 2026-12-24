//! Path resolution and whole-unit checking, independent of evaluation.

use std::collections::HashMap;
use std::ffi::OsString;
use std::fs;
use std::io;
use std::ops::Index;
use std::path::Path;
use std::sync::Arc;

use arcana_diagnostics::Diagnostic;
use arcana_ir::{ExprId, Unit};
use arcana_parser::Parser;
use arcana_semantics::analyze;
use arcana_source::{SourceText, TextRange};

use crate::{Error, ErrorKind};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct UnitId(usize);

/// An expression ID is only meaningful in the unit that produced it.
#[derive(Clone, Copy)]
pub(crate) struct Site {
    pub unit: UnitId,
    pub expr: ExprId,
}

struct Source {
    path: Option<Arc<Path>>,
    code: Unit,
}

#[derive(Default)]
pub(crate) struct Units {
    loaded: Vec<Source>,
    // A failed lookup has no target. Keep it separate from checked units
    // even if its spelling could later become a canonical path.
    requests: HashMap<OsString, Result<Arc<Path>, Error>>,
    files: HashMap<Arc<Path>, Result<Site, Error>>,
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

impl Index<UnitId> for Units {
    type Output = Unit;

    fn index(&self, id: UnitId) -> &Unit {
        &self.loaded[id.0].code
    }
}

impl Units {
    pub fn memory(&mut self, text: SourceText) -> Result<Site, Error> {
        self.register(None, text)
    }

    pub fn file(&mut self, path: &Path) -> Result<Site, Error> {
        // OsString preserves differences such as a trailing directory separator.
        let key = self
            .requests
            .entry(path.as_os_str().to_owned())
            .or_insert_with(|| resolve(path))
            .clone()?;
        if let Some(result) = self.files.get(&key) {
            return result.clone();
        }
        let result = self.read(key.clone());
        self.files.insert(key, result.clone());
        result
    }

    pub fn reference(&mut self, site: Site, range: TextRange) -> Result<Site, Error> {
        let source = &self.loaded[site.unit.0];
        let content = source.code.text(&range);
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
        self.file(&directory.join(content))
    }

    fn read(&mut self, path: Arc<Path>) -> Result<Site, Error> {
        let bytes = fs::read(&path).map_err(|error| Error::io(&path, error))?;
        let text = SourceText::from_bytes(bytes).map_err(|error| {
            Error::source_error(
                ErrorKind::Decode,
                Some(path.clone()),
                None,
                vec![Diagnostic::invalid_utf8(&error)],
            )
        })?;
        self.register(Some(path), text)
    }

    fn register(&mut self, path: Option<Arc<Path>>, text: SourceText) -> Result<Site, Error> {
        let ast = Parser::new(&text).parse().map_err(|error| {
            Error::source_error(ErrorKind::Parse, path.clone(), Some(&text), vec![error])
        })?;
        let code = analyze(&ast).map_err(|errors| {
            Error::source_error(ErrorKind::Static, path.clone(), Some(&text), errors)
        })?;
        let root = Site {
            unit: UnitId(self.loaded.len()),
            expr: code.root(),
        };
        self.loaded.push(Source { path, code });
        Ok(root)
    }

    pub fn error(&self, site: Site, kind: ErrorKind, message: impl Into<String>) -> Error {
        let source = &self.loaded[site.unit.0];
        let range = source.code[site.expr].range.clone();
        Error::source_error(
            kind,
            source.path.clone(),
            Some(source.code.source()),
            vec![Diagnostic::error(message, range)],
        )
    }
}

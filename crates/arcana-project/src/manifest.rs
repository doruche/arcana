use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use arcana_diagnostics::{Diagnostic, FileError};
use arcana_resolver::{Error, dependency_name};
use arcana_source::SourceText;
use toml::Spanned;
use toml::de::{DeTable, DeValue};

use super::{MANIFEST, toolchain};

/// A project with checked dependency declarations.
/// Reading the manifest does not access any dependency's files.
#[derive(Debug)]
pub struct Project {
    /// Canonical directory containing the manifest.
    pub root: PathBuf,
    /// Declared paths keyed by NFC names. Relative paths start at `root`.
    pub dependencies: BTreeMap<String, PathBuf>,
}

impl Project {
    pub(super) fn read(root: &Path) -> Result<Self, Error> {
        let path = root.join(MANIFEST);
        let bytes = fs::read(&path).map_err(|error| FileError::new(&path, error))?;
        let text = SourceText::from_bytes(bytes).map_err(|error| Error::Manifest {
            path: path.clone(),
            text: None,
            diagnostic: Diagnostic::invalid_utf8(&error),
        })?;
        let dependencies = parse(text.as_str()).map_err(|diagnostic| Error::Manifest {
            path,
            text: Some(text),
            diagnostic,
        })?;
        Ok(Self {
            root: root.to_owned(),
            dependencies,
        })
    }
}

fn only_key(table: &DeTable<'_>, expected: &str) -> Result<(), Diagnostic> {
    for key in table.keys() {
        if key.get_ref() != expected {
            return Err(Diagnostic::error(
                format!("unknown key '{key}', expected '{expected}'"),
                key.span(),
            ));
        }
    }
    Ok(())
}

fn dependency_path(name: &str, declaration: &Spanned<DeValue<'_>>) -> Result<PathBuf, Diagnostic> {
    let fields = declaration.get_ref().as_table().ok_or_else(|| {
        Diagnostic::error(
            format!("expected a table for dependency '{name}'"),
            declaration.span(),
        )
    })?;
    only_key(fields, "path")?;
    let value = fields.get("path").ok_or_else(|| {
        Diagnostic::error(
            format!("missing path for dependency '{name}'"),
            declaration.span(),
        )
    })?;
    value
        .get_ref()
        .as_str()
        .filter(|s| !s.is_empty() && !s.contains('\0'))
        .map(PathBuf::from)
        .ok_or_else(|| {
            Diagnostic::error("expected a nonempty path string without NUL", value.span())
        })
}

fn parse(input: &str) -> Result<BTreeMap<String, PathBuf>, Diagnostic> {
    let document = DeTable::parse(input)
        .map_err(|error| Diagnostic::error(error.message(), error.span().unwrap_or_default()))?;
    only_key(document.get_ref(), "dependencies")?;
    let Some(table) = document.get_ref().get("dependencies") else {
        return Ok(BTreeMap::new());
    };
    let declarations = table
        .get_ref()
        .as_table()
        .ok_or_else(|| Diagnostic::error("expected a dependencies table", table.span()))?;
    // TOML maps sort their keys. Check normalized duplicates in source order.
    let mut entries: Vec<_> = declarations.iter().collect();
    entries.sort_by_key(|(name, _)| name.span().start);
    let mut paths = BTreeMap::new();
    for (key, declaration) in entries {
        let name = dependency_name(key.get_ref()).ok_or_else(|| {
            Diagnostic::error(format!("invalid dependency name '{key}'"), key.span())
        })?;
        if toolchain::provides(&name) {
            return Err(Diagnostic::error(
                format!("dependency '{name}' is reserved for the toolchain"),
                key.span(),
            ));
        }
        let path = dependency_path(&name, declaration)?;
        if let Some((_, first)) = paths.insert(name.into_owned(), (path, key.span())) {
            return Err(
                Diagnostic::error(format!("duplicate dependency '{key}'"), key.span())
                    .with_note("first declaration is here", first),
            );
        }
    }
    Ok(paths
        .into_iter()
        .map(|(name, (path, _))| (name, path))
        .collect())
}

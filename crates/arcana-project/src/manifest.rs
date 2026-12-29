use std::collections::BTreeMap;
use std::fs;
use std::num::{NonZeroU8, NonZeroU16, NonZeroU64};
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
        Ok(Self {
            root: root.to_owned(),
            dependencies: read(root, dependencies)?,
        })
    }
}

/// Explicit overrides in one manifest's optional `[fmt]` table.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct FormatSettings {
    pub line_width: Option<NonZeroU16>,
    pub indent_width: Option<NonZeroU8>,
}

impl FormatSettings {
    /// Read only the formatting settings at this project root.
    /// Dependency declarations are not validated.
    pub fn read(root: &Path) -> Result<Self, Error> {
        read(root, |document| {
            let Some(value) = document.get("fmt") else {
                return Ok(Self::default());
            };
            let table = value
                .get_ref()
                .as_table()
                .ok_or_else(|| Diagnostic::error("expected a fmt table", value.span()))?;
            only_keys(table, &["line_width", "indent_width"])?;
            Ok(Self {
                line_width: width(table, "line_width", u16::MAX)?,
                indent_width: width(table, "indent_width", u8::MAX)?,
            })
        })
    }
}

fn width<T: TryFrom<NonZeroU64>>(
    table: &DeTable<'_>,
    key: &str,
    maximum: impl std::fmt::Display,
) -> Result<Option<T>, Diagnostic> {
    let Some(value) = table.get(key) else {
        return Ok(None);
    };
    value
        .get_ref()
        .as_integer()
        .and_then(|number| u64::from_str_radix(number.as_str(), number.radix()).ok())
        .and_then(NonZeroU64::new)
        .and_then(|number| T::try_from(number).ok())
        .map(Some)
        .ok_or_else(|| {
            Diagnostic::error(
                format!("expected '{key}' to be an integer from 1 to {maximum}"),
                value.span(),
            )
        })
}

fn read<T>(
    root: &Path,
    decode: impl FnOnce(&DeTable<'_>) -> Result<T, Diagnostic>,
) -> Result<T, Error> {
    let path = root.join(MANIFEST);
    let bytes = fs::read(&path).map_err(|error| FileError::new(&path, error))?;
    let text = SourceText::from_bytes(bytes).map_err(|error| Error::Manifest {
        path: path.clone(),
        text: None,
        diagnostic: Diagnostic::invalid_utf8(&error),
    })?;
    DeTable::parse(text.as_str())
        .map_err(|error| Diagnostic::error(error.message(), error.span().unwrap_or_default()))
        .and_then(|document| {
            only_keys(document.get_ref(), &["dependencies", "fmt"])?;
            decode(document.get_ref())
        })
        .map_err(|diagnostic| Error::Manifest {
            path,
            text: Some(text),
            diagnostic,
        })
}

fn only_keys(table: &DeTable<'_>, expected: &[&str]) -> Result<(), Diagnostic> {
    for key in table.keys() {
        if !expected.iter().any(|&name| key.get_ref() == name) {
            return Err(Diagnostic::error(
                format!(
                    "unknown key '{key}', expected '{}'",
                    expected.join("' or '")
                ),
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
    only_keys(fields, &["path"])?;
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

fn dependencies(document: &DeTable<'_>) -> Result<BTreeMap<String, PathBuf>, Diagnostic> {
    let Some(table) = document.get("dependencies") else {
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

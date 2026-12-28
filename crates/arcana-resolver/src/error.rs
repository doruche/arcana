use std::fmt;
use std::path::PathBuf;

use arcana_diagnostics::{Diagnostic, FileError, single_line};
use arcana_source::SourceText;

/// A lookup failure before the target's source is read.
#[derive(Clone, Debug)]
pub enum Error {
    /// The reference itself is malformed.
    InvalidReference(String),
    /// The requested dependency is unavailable from this origin.
    Dependency(String),
    /// A manifest diagnostic with its file path and available source text.
    Manifest {
        path: PathBuf,
        text: Option<SourceText>,
        diagnostic: Diagnostic,
    },
    /// A filesystem operation failed.
    Io(FileError),
}

impl From<FileError> for Error {
    fn from(error: FileError) -> Self {
        Self::Io(error)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidReference(message) | Self::Dependency(message) => {
                f.write_str(&single_line(message))
            },
            Self::Manifest {
                path,
                text,
                diagnostic,
            } => {
                write!(
                    f,
                    "{}",
                    diagnostic.display(&path.to_string_lossy(), text.as_ref())
                )
            },
            Self::Io(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => error.source(),
            _ => None,
        }
    }
}

use std::fmt;
use std::io;
use std::path::PathBuf;
use std::sync::Arc;

use arcana_diagnostics::Diagnostic;
use arcana_source::SourceText;

/// A lookup failure before the target's source is read.
#[derive(Clone, Debug)]
pub enum Error {
    /// The reference itself is malformed.
    InvalidReference(String),
    /// The requested dependency is unavailable from this origin.
    Dependency(String),
    /// A dependency declaration is invalid at a particular input location.
    Manifest {
        path: PathBuf,
        text: Option<SourceText>,
        diagnostic: Diagnostic,
    },
    /// A filesystem operation failed.
    Io {
        path: PathBuf,
        error: Arc<io::Error>,
    },
}

impl Error {
    /// Attach a failed operation to the path that was requested.
    pub fn io(path: impl Into<PathBuf>, error: impl Into<Arc<io::Error>>) -> Self {
        Self::Io {
            path: path.into(),
            error: error.into(),
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidReference(message) | Self::Dependency(message) => f.write_str(message),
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
            Self::Io { path, error } => write!(f, "{}: {error}", path.display()),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { error, .. } => Some(error.as_ref()),
            _ => None,
        }
    }
}

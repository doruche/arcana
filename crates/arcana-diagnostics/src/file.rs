use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::{display_path, single_line};

/// An I/O failure at the path used for the operation.
/// Clones share the original path and error.
#[derive(Clone, Debug)]
pub struct FileError(Arc<Failure>);

#[derive(Debug)]
struct Failure {
    path: PathBuf,
    error: io::Error,
}

impl FileError {
    /// Attach a failed operation to the path that was requested.
    pub fn new(path: impl Into<PathBuf>, error: io::Error) -> Self {
        Self(Arc::new(Failure {
            path: path.into(),
            error,
        }))
    }

    /// The exact path spelling used for the failed operation.
    pub fn path(&self) -> &Path {
        &self.0.path
    }

    /// The underlying error, also returned by [`std::error::Error::source`].
    pub fn io_error(&self) -> &io::Error {
        &self.0.error
    }
}

impl fmt::Display for FileError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}: {}",
            display_path(self.path()),
            single_line(&self.io_error().to_string())
        )
    }
}

impl std::error::Error for FileError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(self.io_error())
    }
}

use std::fmt;
use std::io;
use std::path::Path;
use std::sync::Arc;

use arcana_diagnostics::Diagnostic;
use arcana_source::SourceText;

/// A category a consumer can handle without parsing a diagnostic message.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ErrorKind {
    /// A path could not be resolved or read as a regular file.
    Io,
    /// A reference has invalid contents or belongs to an in-memory entry.
    InvalidReference,
    /// Input bytes do not form valid UTF-8.
    Decode,
    /// Scanning or parsing failed.
    Parse,
    /// The unit contains unresolved names or duplicate declarations or fields.
    Static,
    /// Evaluation demanded a computation already establishing its result.
    CyclicDemand,
    /// An operation received an incompatible value kind.
    TypeMismatch,
    /// A call supplied too few or too many arguments.
    ArityMismatch,
    /// A selector named an absent record field.
    MissingField,
    /// A numeric list index was negative or fractional.
    InvalidIndex,
    /// A nonnegative integer index was at least the length of the list.
    IndexOutOfBounds,
    /// The divisor of `/` or `%` was zero.
    DivisionByZero,
    /// An equality operation reached two functions.
    FunctionComparison,
    /// A handle came from a different evaluation.
    ForeignValue,
}

/// A retained failure. Several deferred computations can share one cause.
#[derive(Clone)]
pub struct Error(Arc<Failure>);

enum Failure {
    Io {
        path: Arc<Path>,
        error: io::Error,
    },
    Source {
        kind: ErrorKind,
        path: Option<Arc<Path>>,
        text: Option<SourceText>,
        diagnostics: Vec<Diagnostic>,
    },
    ForeignValue,
}

impl Error {
    pub(crate) fn io(path: &Path, error: io::Error) -> Self {
        Self(Arc::new(Failure::Io {
            path: path.into(),
            error,
        }))
    }

    pub(crate) fn source_error(
        kind: ErrorKind,
        path: Option<Arc<Path>>,
        text: Option<&SourceText>,
        diagnostics: Vec<Diagnostic>,
    ) -> Self {
        Self(Arc::new(Failure::Source {
            kind,
            path,
            text: text.cloned(),
            diagnostics,
        }))
    }

    pub(crate) fn foreign_value() -> Self {
        Self(Arc::new(Failure::ForeignValue))
    }

    /// Returns the category of the original failure, including on a repeated demand.
    pub fn kind(&self) -> ErrorKind {
        match &*self.0 {
            Failure::Io { .. } => ErrorKind::Io,
            Failure::Source { kind, .. } => *kind,
            Failure::ForeignValue => ErrorKind::ForeignValue,
        }
    }

    /// The file containing the failure or the path of a failed I/O operation.
    pub fn path(&self) -> Option<&Path> {
        match &*self.0 {
            Failure::Io { path, .. } => Some(path),
            Failure::Source { path, .. } => path.as_deref(),
            Failure::ForeignValue => None,
        }
    }

    /// The original text when available, including any leading UTF-8 signature.
    pub fn source_text(&self) -> Option<&SourceText> {
        match &*self.0 {
            Failure::Source { text, .. } => text.as_ref(),
            _ => None,
        }
    }

    /// Byte ranges refer to the unit that caused the error. An I/O error or
    /// a handle from another evaluation has no source diagnostics.
    pub fn diagnostics(&self) -> &[Diagnostic] {
        match &*self.0 {
            Failure::Source { diagnostics, .. } => diagnostics,
            _ => &[],
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match &*self.0 {
            Failure::Io { error, .. } => Some(error),
            _ => None,
        }
    }
}

// Reporting a failure should not dump the source or its line index.
impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}: {self}", self.kind())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &*self.0 {
            Failure::ForeignValue => f.write_str("value belongs to another evaluation"),
            Failure::Io { path, error } => write!(f, "{}: {error}", path.display()),
            Failure::Source {
                path,
                text,
                diagnostics,
                ..
            } => {
                let name = path
                    .as_deref()
                    .map_or_else(|| "<memory>".into(), Path::to_string_lossy);
                for (index, diagnostic) in diagnostics.iter().enumerate() {
                    if index > 0 {
                        writeln!(f)?;
                    }
                    write!(f, "{}", diagnostic.display(&name, text.as_ref()))?;
                }
                Ok(())
            },
        }
    }
}

use std::borrow::Cow;
use std::fmt;
use std::path::Path;
use std::sync::Arc;

use arcana_diagnostics::{Diagnostic, FileError, Note};
use arcana_source::SourceText;

/// A category a consumer can handle without parsing a diagnostic message.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ErrorKind {
    /// A filesystem operation failed while resolving or reading a path.
    Io,
    /// A reference has invalid contents or lacks a resolution directory.
    InvalidReference,
    /// A named dependency could not be found in the referring environment.
    Dependency,
    /// A dependency declaration or the document containing it is invalid.
    Manifest,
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
    /// A native operation rejected a value of the expected kind.
    InvalidArgument,
    /// A program explicitly reported an error through `core.error`.
    ExplicitError,
    /// A handle came from a different evaluation.
    ForeignHandle,
}

/// A retained failure. Several deferred computations can share one cause.
///
/// Display abbreviates long demand paths. Use `format!("{error:#}")` for
/// all retained locations or [`Self::context`] to inspect them individually.
/// For I/O failures, [`std::error::Error::source`] returns the I/O error.
#[derive(Clone)]
pub struct Error {
    cause: Arc<Failure>,
    context: Option<Arc<ErrorContext>>,
}

/// A location explaining why the failing computation was demanded.
/// Its note refers to this input, which may differ from the cause's input.
pub struct ErrorContext {
    path: Option<Arc<Path>>,
    text: SourceText,
    note: Note,
    next: Option<Arc<Self>>,
}

impl ErrorContext {
    /// The file containing this location, or `None` for an in-memory entry.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// The source containing the note's byte range.
    pub fn source_text(&self) -> &SourceText {
        &self.text
    }

    /// The explanation and its range in [`Self::source_text`].
    pub fn note(&self) -> &Note {
        &self.note
    }
}

// Shared computations retain suffixes of a demand path. Release an unshared
// chain iteratively, including when the last owner outlives the evaluation.
impl Drop for ErrorContext {
    fn drop(&mut self) {
        let mut link = self.next.take();
        while let Some(mut inner) = link.and_then(Arc::into_inner) {
            link = inner.next.take();
        }
    }
}

fn source_name(path: Option<&Path>) -> Cow<'_, str> {
    path.map_or_else(|| "<memory>".into(), Path::to_string_lossy)
}

impl fmt::Display for ErrorContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let name = source_name(self.path());
        write!(f, "{}", self.note.display(&name, Some(&self.text)))
    }
}

impl fmt::Debug for ErrorContext {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

enum Failure {
    Io(FileError),
    Source {
        kind: ErrorKind,
        path: Option<Arc<Path>>,
        text: Option<SourceText>,
        diagnostics: Vec<Diagnostic>,
    },
    ForeignHandle,
}

impl From<FileError> for Error {
    fn from(error: FileError) -> Self {
        Self::new(Failure::Io(error))
    }
}

impl Error {
    fn new(cause: Failure) -> Self {
        Self {
            cause: Arc::new(cause),
            context: None,
        }
    }

    pub(crate) fn with_context(
        mut self,
        path: Option<Arc<Path>>,
        text: SourceText,
        note: Note,
    ) -> Self {
        self.context = Some(Arc::new(ErrorContext {
            path,
            text,
            note,
            next: self.context,
        }));
        self
    }

    /// Selected locations leading to the cause, from the outermost demand inward.
    /// Calls that return directly to the same operation can share a single
    /// frame, so intermediate calls may be absent even in the full display.
    ///
    /// Each note refers to its own [`ErrorContext::source_text`].
    /// Observing a retained handle starts a new demand, so this path excludes
    /// earlier consumer navigation. See [`Self::diagnostics`] for the original
    /// source diagnostics.
    ///
    /// ```rust
    /// use arcana::{ErrorKind, evaluate};
    ///
    /// let source = "{ a: [1, 2] } == { a: [1, 1 / 0] }";
    /// let mut eval = evaluate(source)?;
    /// let error = eval.observe(eval.root()).unwrap_err();
    /// drop(eval);
    ///
    /// assert_eq!(error.kind(), ErrorKind::DivisionByZero);
    /// let location = error.context().next().unwrap();
    /// assert_eq!(location.note().message, "while comparing .a[1]");
    /// let range = location.note().range.clone();
    /// assert_eq!(location.source_text().slice(range), Some(source));
    /// # Ok::<(), arcana::Error>(())
    /// ```
    pub fn context(&self) -> impl Iterator<Item = &ErrorContext> {
        std::iter::successors(self.context.as_deref(), |item| item.next.as_deref())
    }

    pub(crate) fn source_error(
        kind: ErrorKind,
        path: Option<Arc<Path>>,
        text: Option<&SourceText>,
        diagnostics: Vec<Diagnostic>,
    ) -> Self {
        Self::new(Failure::Source {
            kind,
            path,
            text: text.cloned(),
            diagnostics,
        })
    }

    pub(crate) fn foreign_handle() -> Self {
        Self::new(Failure::ForeignHandle)
    }

    /// Returns the category of the original failure, including on a repeated demand.
    pub fn kind(&self) -> ErrorKind {
        match &*self.cause {
            Failure::Io(_) => ErrorKind::Io,
            Failure::Source { kind, .. } => *kind,
            Failure::ForeignHandle => ErrorKind::ForeignHandle,
        }
    }

    /// The file containing the failure or the path of a failed I/O operation.
    pub fn path(&self) -> Option<&Path> {
        match &*self.cause {
            Failure::Io(error) => Some(error.path()),
            Failure::Source { path, .. } => path.as_deref(),
            Failure::ForeignHandle => None,
        }
    }

    /// The original text when available, including any leading UTF-8 signature.
    pub fn source_text(&self) -> Option<&SourceText> {
        match &*self.cause {
            Failure::Source { text, .. } => text.as_ref(),
            _ => None,
        }
    }

    /// Byte ranges refer to the unit or manifest that caused the error.
    /// An I/O error or a handle from another evaluation has no source diagnostics.
    pub fn diagnostics(&self) -> &[Diagnostic] {
        match &*self.cause {
            Failure::Source { diagnostics, .. } => diagnostics,
            _ => &[],
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match &*self.cause {
            Failure::Io(error) => error.source(),
            _ => None,
        }
    }
}

// Reporting a failure should not dump the source or its line index.
impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}: ", self.kind())?;
        fmt::Display::fmt(self, f)
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &*self.cause {
            Failure::ForeignHandle => f.write_str("handle belongs to another evaluation"),
            Failure::Io(error) => error.fmt(f),
            Failure::Source {
                path,
                text,
                diagnostics,
                ..
            } => {
                let name = source_name(path.as_deref());
                for (index, diagnostic) in diagnostics.iter().enumerate() {
                    if index > 0 {
                        writeln!(f)?;
                    }
                    write!(f, "{}", diagnostic.display(&name, text.as_ref()))?;
                }
                Ok(())
            },
        }?;
        // Show both the original request and the demand closest to the cause.
        const KEEP: usize = 4;
        let middle = KEEP..self.context().count().saturating_sub(KEEP);
        for (index, entry) in self.context().enumerate() {
            if !f.alternate() && middle.len() > 1 && middle.contains(&index) {
                if index == middle.start {
                    write!(f, "\nnote: {} intervening locations omitted", middle.len())?;
                }
            } else {
                write!(f, "\n{entry}")?;
            }
        }
        Ok(())
    }
}

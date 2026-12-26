//! Compiled units and the source locations of their computations.

mod files;

use std::collections::HashMap;
use std::fmt;
use std::ops::Index;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use arcana_computation::{Action, CodeId, Computation, Continuation, Unit, lower};
use arcana_diagnostics::{Diagnostic, Note};
use arcana_parser::Parser;
use arcana_resolver::Resolver;
use arcana_semantics::analyze;
use arcana_source::{SourceText, TextRange};

use crate::{Error, ErrorKind};

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct UnitId(usize);

/// A code ID is only meaningful in the unit that produced it.
#[derive(Clone, Copy)]
pub(crate) struct Site {
    pub unit: UnitId,
    pub code: CodeId,
}

/// The source of a deferred computation, retained independently of the evaluation.
/// Display shows the file name, line and column of the expression's start.
#[derive(Clone)]
pub struct Origin {
    path: Option<Arc<Path>>,
    text: SourceText,
    range: TextRange,
}

impl Origin {
    /// The canonical source file, or `None` for an in-memory entry.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// The complete source containing this expression.
    pub fn source_text(&self) -> &SourceText {
        &self.text
    }

    /// The expression's half-open byte range in [`Self::source_text`].
    pub fn range(&self) -> TextRange {
        self.range.clone()
    }
}

impl fmt::Display for Origin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let path = self.path().unwrap_or_else(|| Path::new("<memory>"));
        let start = self
            .text
            .position(self.range.start)
            .expect("checked expression");
        write!(f, "{}:{}:{}", path.display(), start.line, start.column)
    }
}

impl fmt::Debug for Origin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self, f)
    }
}

// A directory supplies a lookup context without assigning a file identity
// to the in-memory entry.
enum Input {
    File(Arc<Path>),
    Memory(Option<PathBuf>),
}

impl Input {
    fn path(&self) -> Option<Arc<Path>> {
        match self {
            Self::File(path) => Some(path.clone()),
            Self::Memory(_) => None,
        }
    }

    fn directory(&self) -> Option<&Path> {
        match self {
            Self::File(path) => path.parent(),
            Self::Memory(base) => base.as_deref(),
        }
    }
}

struct Source {
    input: Input,
    code: Unit,
}

#[derive(Default)]
pub(crate) struct Units {
    loaded: Vec<Source>,
    resolver: Resolver,
    checked: HashMap<Arc<Path>, Result<UnitId, Error>>,
}

impl Index<Site> for Units {
    type Output = Computation;

    fn index(&self, site: Site) -> &Computation {
        &self[site.unit][site.code]
    }
}

impl Index<UnitId> for Units {
    type Output = Unit;

    fn index(&self, id: UnitId) -> &Unit {
        &self.loaded[id.0].code
    }
}

impl Units {
    pub fn new(resolver: Resolver) -> Self {
        Self {
            resolver,
            ..Self::default()
        }
    }

    pub fn memory(&mut self, text: SourceText) -> Result<UnitId, Error> {
        self.register(Input::Memory(None), text)
    }

    pub fn root(&self, unit: UnitId) -> Site {
        Site {
            unit,
            code: self[unit].root(),
        }
    }

    fn register(&mut self, input: Input, text: SourceText) -> Result<UnitId, Error> {
        let ast = Parser::new(&text).parse().map_err(|error| {
            Error::source_error(ErrorKind::Parse, input.path(), Some(&text), vec![error])
        })?;
        let bound = analyze(&ast).map_err(|errors| {
            Error::source_error(ErrorKind::Static, input.path(), Some(&text), errors)
        })?;
        drop(ast);
        let code = lower(&bound);
        let id = UnitId(self.loaded.len());
        self.loaded.push(Source { input, code });
        Ok(id)
    }

    pub fn origin(&self, site: Site) -> Origin {
        let source = &self.loaded[site.unit.0];
        Origin {
            path: source.input.path(),
            text: source.code.source().clone(),
            range: source.code[site.code].range.clone(),
        }
    }

    pub fn delayed_call(&self, error: Error, site: Site) -> Error {
        if !matches!(
            self[site].action,
            Action::Eval {
                then: Continuation::Apply(_),
                ..
            }
        ) {
            return error;
        }
        let at = self.origin(site);
        // A cross-unit call already has a context frame. Other failures
        // (e.g. arity errors) point to the call itself.
        if error
            .context()
            .next()
            .is_some_and(|c| c.path() == at.path() && c.note().range == at.range)
            || (error.path() == at.path()
                && error.diagnostics().iter().any(|d| d.range == at.range))
        {
            return error;
        }
        self.context(error, site, "while evaluating this call")
    }

    pub fn context(&self, error: Error, site: Site, message: impl Into<String>) -> Error {
        let source = &self.loaded[site.unit.0];
        error.with_context(
            source.input.path(),
            source.code.source().clone(),
            Note {
                message: message.into(),
                range: source.code[site.code].range.clone(),
            },
        )
    }

    pub fn error(&self, site: Site, kind: ErrorKind, message: impl Into<String>) -> Error {
        let source = &self.loaded[site.unit.0];
        let range = source.code[site.code].range.clone();
        Error::source_error(
            kind,
            source.input.path(),
            Some(source.code.source()),
            vec![Diagnostic::error(message, range)],
        )
    }
}

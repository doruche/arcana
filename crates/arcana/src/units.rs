//! Checked units and the source locations of their expressions.

mod files;

use std::collections::HashMap;
use std::ops::Index;
use std::path::Path;
use std::sync::Arc;

use arcana_diagnostics::{Diagnostic, Note};
use arcana_ir::{Expr, ExprId, Unit};
use arcana_parser::Parser;
use arcana_resolver::Resolver;
use arcana_semantics::analyze;
use arcana_source::SourceText;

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
    resolver: Resolver,
    checked: HashMap<Arc<Path>, Result<UnitId, Error>>,
}

impl Index<Site> for Units {
    type Output = Expr;

    fn index(&self, site: Site) -> &Expr {
        &self[site.unit][site.expr]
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
        self.register(None, text)
    }

    pub fn root(&self, unit: UnitId) -> Site {
        Site {
            unit,
            expr: self[unit].root(),
        }
    }

    fn register(&mut self, path: Option<Arc<Path>>, text: SourceText) -> Result<UnitId, Error> {
        let ast = Parser::new(&text).parse().map_err(|error| {
            Error::source_error(ErrorKind::Parse, path.clone(), Some(&text), vec![error])
        })?;
        let code = analyze(&ast).map_err(|errors| {
            Error::source_error(ErrorKind::Static, path.clone(), Some(&text), errors)
        })?;
        let id = UnitId(self.loaded.len());
        self.loaded.push(Source { path, code });
        Ok(id)
    }

    pub fn context(&self, error: Error, site: Site, message: impl Into<String>) -> Error {
        let source = &self.loaded[site.unit.0];
        error.with_context(
            source.path.clone(),
            source.code.source().clone(),
            Note {
                message: message.into(),
                range: source.code[site.expr].range.clone(),
            },
        )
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

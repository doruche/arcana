//! Low-level construction for IR producers.
//!
//! Use only IDs allocated by the same builder. The producer is responsible
//! for source correspondence, lexical scoping and the other unit invariants.

mod check;

use arcana_source::{SourceText, TextRange};

use super::{Binding, BindingId, BindingKind, Expr, ExprId, ExprKind, Name, Unit};

/// Pending declarations stay private to construction.
pub struct Builder {
    source: SourceText,
    expressions: Vec<Expr>,
    bindings: Vec<(Name, Option<BindingKind>)>,
}

impl Builder {
    pub fn new(source: &SourceText) -> Self {
        Self {
            source: source.clone(),
            expressions: Vec::new(),
            bindings: Vec::new(),
        }
    }

    /// Emit an occurrence after its structural children, including any
    /// definition values. References can use pending declarations.
    pub fn expression(&mut self, range: TextRange, kind: ExprKind) -> ExprId {
        let id = ExprId::new(self.expressions.len());
        self.expressions.push(Expr { range, kind });
        id
    }

    /// Reserve an ID before constructing any expressions that can refer to it.
    pub fn declare(&mut self, name: Name) -> BindingId {
        let id = BindingId(self.bindings.len());
        self.bindings.push((name, None));
        id
    }

    /// Complete a declaration exactly once.
    pub fn bind(&mut self, id: BindingId, kind: BindingKind) {
        let slot = &mut self.bindings[id.0].1;
        assert!(slot.is_none(), "binding already complete");
        *slot = Some(kind);
    }

    /// # Panics
    ///
    /// Panics if a declaration is incomplete, the structure is invalid,
    /// or the recorded ranges do not fit the source and the enclosing nodes.
    pub fn finish(self, root: ExprId) -> Unit {
        assert!(
            root.index() < self.expressions.len(),
            "missing root expression"
        );
        let bindings = self
            .bindings
            .into_iter()
            .map(|(name, kind)| Binding {
                name,
                kind: kind.expect("incomplete binding"),
            })
            .collect();
        let mut unit = Unit {
            source: self.source,
            root,
            expressions: self.expressions,
            bindings,
            lexical: Default::default(),
        };
        unit.lexical = check::structure(&unit);
        unit
    }
}

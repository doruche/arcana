//! Check the structural tree without unfolding lexical references.

use arcana_source::TextRange;

use crate::{BindingId, BindingKind, BindingPosition, ExprId, ExprKind, Lexical, Name, Unit};

pub(super) fn structure(unit: &Unit) -> Lexical {
    let mut parents = vec![None; unit.expressions.len()];
    let mut positions = vec![None; unit.bindings.len()];
    parents[unit.root.index()] = Some(unit.root);

    // Children precede their parent in storage. In reverse order, a node
    // must already be attached and all enclosing scopes must be known.
    for (index, expr) in unit.expressions.iter().enumerate().rev() {
        assert!(parents[index].is_some(), "detached IR expression");
        let text = unit.text(&expr.range);
        assert!(!text.is_empty(), "empty IR expression range");
        let mut parts = Parts {
            unit,
            parent: ExprId::new(index),
            remaining: expr.range.clone(),
            parents: &mut parents,
            positions: &mut positions,
        };
        match &expr.kind {
            ExprKind::Integer | ExprKind::String(_) | ExprKind::Boolean(_) | ExprKind::Null => {},
            ExprKind::SourceRef { content_range } => {
                assert!(
                    text.starts_with('<')
                        && text.ends_with('>')
                        && *content_range == (expr.range.start + 1..expr.range.end - 1),
                    "invalid source reference range"
                );
            },
            ExprKind::Reference(id) => {
                let owner = parts.positions[id.0]
                    .expect("reference outside its scope")
                    .owner;
                assert!(
                    unit[owner].range.contains(&expr.range.start),
                    "reference outside its scope"
                );
            },
            ExprKind::List(items) => {
                for &item in items {
                    parts.child(item);
                }
            },
            ExprKind::Record(fields) => {
                for field in fields {
                    parts.name(&field.name);
                    parts.child(field.value);
                }
            },
            ExprKind::Prefix { operand, .. } => parts.child(*operand),
            ExprKind::Binary { left, right, .. } => {
                parts.child(*left);
                parts.child(*right);
            },
            ExprKind::Call { callee, arguments } => {
                parts.child(*callee);
                for &argument in arguments {
                    parts.child(argument);
                }
            },
            ExprKind::FieldAccess { record, name } => {
                parts.child(*record);
                parts.name(name);
            },
            ExprKind::Index { collection, index } => {
                parts.child(*collection);
                parts.child(*index);
            },
            ExprKind::Lambda { parameters, body } => {
                for (i, &id) in parameters.iter().enumerate() {
                    assert_eq!(
                        parts.binding(id, i),
                        BindingKind::Parameter,
                        "expected parameter"
                    );
                }
                parts.child(*body);
            },
            ExprKind::If {
                condition,
                consequent,
                alternative,
            } => {
                parts.child(*condition);
                parts.child(*consequent);
                parts.child(*alternative);
            },
            ExprKind::Where { body, definitions } => {
                parts.child(*body);
                for (i, &id) in definitions.iter().enumerate() {
                    let BindingKind::Definition { value } = parts.binding(id, i) else {
                        panic!("expected definition")
                    };
                    parts.child(value);
                }
            },
        }
    }
    let positions: Vec<_> = positions
        .into_iter()
        .map(|p| p.expect("detached binding"))
        .collect();
    let closed = closed_expressions(unit, &positions, parents);
    Lexical { positions, closed }
}

// Children precede parents. For each subtree, only a reference to a
// declaration outside it can have an owner later than its root. Propagate
// the largest such index upwards in one pass, without following bindings.
fn closed_expressions(
    unit: &Unit,
    positions: &[BindingPosition],
    parents: Vec<Option<ExprId>>,
) -> Vec<bool> {
    let mut outermost = vec![0; parents.len()];
    let mut closed = Vec::with_capacity(parents.len());
    for (i, parent) in parents.into_iter().enumerate() {
        if let ExprKind::Reference(binding) = unit.expressions[i].kind {
            outermost[i] = positions[binding.0].owner.index();
        }
        closed.push(outermost[i] <= i);
        let p = parent.expect("attached expression").index();
        outermost[p] = outermost[p].max(outermost[i]);
    }
    closed
}

struct Parts<'a> {
    unit: &'a Unit,
    parent: ExprId,
    remaining: TextRange,
    parents: &'a mut [Option<ExprId>],
    positions: &'a mut [Option<BindingPosition>],
}

impl Parts<'_> {
    fn accept(&mut self, range: &TextRange) {
        assert!(
            self.remaining.start <= range.start && range.end <= self.remaining.end,
            "IR parts must follow source order inside their parent"
        );
        self.remaining.start = range.end;
    }

    fn child(&mut self, child: ExprId) {
        assert!(
            child.index() < self.parent.index(),
            "IR child must precede its parent"
        );
        assert!(
            self.parents[child.index()].replace(self.parent).is_none(),
            "IR expression used more than once"
        );
        self.accept(&self.unit[child].range);
    }

    fn name(&mut self, name: &Name) {
        assert!(!self.unit.text(&name.range).is_empty(), "empty name range");
        self.accept(&name.range);
    }

    fn binding(&mut self, id: BindingId, index: usize) -> BindingKind {
        let position = BindingPosition {
            owner: self.parent,
            index,
        };
        assert!(
            self.positions[id.0].replace(position).is_none(),
            "binding has multiple owners"
        );
        let binding = &self.unit[id];
        self.name(&binding.name);
        binding.kind
    }
}

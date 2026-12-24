//! Check the structural tree without unfolding lexical references.

use arcana_source::TextRange;

use crate::{BindingId, BindingKind, ExprId, ExprKind, Name, Unit};

pub(super) fn structure(unit: &Unit) {
    let mut attached = vec![false; unit.expressions.len()];
    let mut owners = vec![None; unit.bindings.len()];
    attached[unit.root.index()] = true;

    // Children precede their parent in storage. In reverse order, a node
    // must already be attached and all enclosing scopes must be known.
    for (index, expr) in unit.expressions.iter().enumerate().rev() {
        assert!(attached[index], "detached IR expression");
        let text = unit.text(&expr.range);
        assert!(!text.is_empty(), "empty IR expression range");
        let mut parts = Parts {
            unit,
            parent: ExprId::new(index),
            remaining: expr.range.clone(),
            attached: &mut attached,
            owners: &mut owners,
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
                let owner = parts.owners[id.0].expect("reference outside its scope");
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
                for &id in parameters {
                    assert_eq!(
                        parts.binding(id),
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
                for &id in definitions {
                    let BindingKind::Definition { value } = parts.binding(id) else {
                        panic!("expected definition")
                    };
                    parts.child(value);
                }
            },
        }
    }
    assert!(owners.iter().all(Option::is_some), "detached binding");
}

struct Parts<'a> {
    unit: &'a Unit,
    parent: ExprId,
    remaining: TextRange,
    attached: &'a mut [bool],
    owners: &'a mut [Option<ExprId>],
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
            !self.attached[child.index()],
            "IR expression used more than once"
        );
        self.attached[child.index()] = true;
        self.accept(&self.unit[child].range);
    }

    fn name(&mut self, name: &Name) {
        assert!(!self.unit.text(&name.range).is_empty(), "empty name range");
        self.accept(&name.range);
    }

    fn binding(&mut self, id: BindingId) -> BindingKind {
        assert!(
            self.owners[id.0].replace(self.parent).is_none(),
            "binding has multiple owners"
        );
        let binding = &self.unit[id];
        self.name(&binding.name);
        binding.kind
    }
}

//! Check the lexical tree before deriving any inputs. Reads never follow
//! bindings, and the check needs no capture sets or source tree.

#[cfg(test)]
mod tests;

use std::collections::HashMap;

use super::{
    Action, CodeEntry, CodeId, Continuation, Form, Local, Operand, SourceSite, SourceText, Template,
};

pub(super) fn structure(
    source: &SourceText,
    root: &Template,
    code: &[CodeEntry],
    sites: &[SourceSite],
) {
    for site in sites {
        assert!(
            !site.range.is_empty() && source.slice(site.range.clone()).is_some(),
            "invalid source site range"
        );
    }

    let mut seen = vec![false; code.len()];
    let mut tree = Tree {
        site_count: sites.len(),
        ..Tree::default()
    };
    tree.delay(root);
    while let Some((id, depth)) = tree.pending.pop() {
        // All children of a lambda or recursive group see its whole
        // declaration list. Restore the parent's prefix between siblings.
        tree.active.truncate(depth);
        let visited = seen.get_mut(id.0).expect("invalid code ID");
        assert!(!*visited, "repeated code entry {id:?}");
        *visited = true;
        let entry = &code[id.0];
        assert!(entry.site.0 < sites.len(), "invalid operation site");
        match &entry.action {
            Action::Force(local) => tree.read(*local),
            Action::Return(Form::List(items)) => tree.operands(items),
            Action::Return(Form::Record(fields)) => {
                for (_, value) in fields.iter().rev() {
                    tree.operand(value);
                }
            },
            Action::Return(Form::Arcanum(value)) => tree.operand(value),
            Action::Return(Form::Function(lambda)) => {
                for &local in &lambda.parameters {
                    tree.declare(local);
                }
                tree.child(lambda.body);
            },
            Action::LetRec {
                definitions, body, ..
            } => {
                for &(local, _) in definitions {
                    tree.declare(local);
                }
                for (_, rhs) in definitions.iter().rev() {
                    tree.delay(rhs);
                }
                tree.child(*body);
            },
            Action::Eval { first, then, .. } => {
                tree.continuation(then);
                tree.child(*first);
            },
            Action::Load { content } => assert!(
                source
                    .slice(content.clone())
                    .is_some_and(|text| !text.contains('>'))
                    && source.as_str()[..content.start].ends_with('<')
                    && source.as_str()[content.end..].starts_with('>'),
                "invalid source reference range"
            ),
            Action::Return(Form::Integer(digits)) => assert!(
                source
                    .slice(digits.clone())
                    .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit())),
                "invalid integer range"
            ),
            Action::Return(Form::Boolean(_) | Form::Null | Form::String(_)) => {},
        }
    }
    assert!(
        seen.into_iter().all(|visited| visited),
        "detached code entry"
    );
}

#[derive(Default)]
struct Tree {
    site_count: usize,
    pending: Vec<(CodeId, usize)>,
    active: Vec<Local>,
    positions: HashMap<Local, usize>,
}

impl Tree {
    fn child(&mut self, id: CodeId) {
        self.pending.push((id, self.active.len()));
    }

    fn delay(&mut self, template: &Template) {
        assert!(
            template.origin.0 < self.site_count,
            "invalid template origin"
        );
        self.child(template.code);
    }

    fn continuation(&mut self, then: &Continuation) {
        match then {
            Continuation::Apply(args) => self.operands(args.operands()),
            Continuation::Branch { yes, no } => {
                self.child(*no);
                self.child(*yes);
            },
            Continuation::Index(right)
            | Continuation::ShortCircuit { right, .. }
            | Continuation::Equal { right, .. }
            | Continuation::Arithmetic { right, .. }
            | Continuation::Order { right, .. } => self.child(*right),
            Continuation::Select(_)
            | Continuation::Negate
            | Continuation::Not
            | Continuation::Decipher => {},
        }
    }

    fn operands(&mut self, items: &[Operand]) {
        for item in items.iter().rev() {
            self.operand(item);
        }
    }

    fn operand(&mut self, operand: &Operand) {
        match operand {
            Operand::Reuse(local) => self.read(*local),
            Operand::Delay(template) => self.delay(template),
        }
    }

    fn declare(&mut self, local: Local) {
        assert!(
            self.positions.insert(local, self.active.len()).is_none(),
            "duplicate local {local:?}"
        );
        assert!(
            self.active.last().is_none_or(|&last| last < local),
            "local {local:?} out of declaration order"
        );
        self.active.push(local);
    }

    fn read(&self, local: Local) {
        // A previous sibling can have declared a different local at this
        // depth. Check the actual name on the current path.
        assert_eq!(
            self.positions.get(&local).and_then(|&i| self.active.get(i)),
            Some(&local),
            "read outside lexical scope"
        );
    }
}

use std::collections::HashMap;
use std::sync::Arc;

use arcana_ir::BindingId;
use arcana_source::TextRange;

/// Each reference needs one lookup regardless of the nesting depth.
#[derive(Default)]
pub(super) struct Scopes {
    visible: HashMap<Arc<str>, Declaration>,
    stack: Vec<Scope>,
}

struct Declaration {
    depth: usize,
    range: TextRange,
    id: BindingId,
}

struct Scope {
    bindings: Vec<BindingId>,
    restore: Vec<(Arc<str>, Option<Declaration>)>,
}

impl Scopes {
    pub(super) fn enter(&mut self, count: usize) {
        self.stack.push(Scope {
            bindings: Vec::with_capacity(count),
            restore: Vec::with_capacity(count),
        });
    }

    /// Keep the original declaration visible on a duplicate. Only a
    /// declaration at a shallower depth can be shadowed.
    pub(super) fn insert(
        &mut self,
        name: Arc<str>,
        range: TextRange,
        id: BindingId,
    ) -> Result<(), TextRange> {
        let depth = self.stack.len();
        let scope = self.stack.last_mut().expect("active lexical scope");
        scope.bindings.push(id);
        if let Some(first) = self.visible.get(&name)
            && first.depth == depth
        {
            return Err(first.range.clone());
        }
        let previous = self
            .visible
            .insert(name.clone(), Declaration { depth, range, id });
        scope.restore.push((name, previous));
        Ok(())
    }

    pub(super) fn lookup(&self, name: &str) -> Option<BindingId> {
        self.visible.get(name).map(|declaration| declaration.id)
    }

    pub(super) fn exit(&mut self) -> Vec<BindingId> {
        let scope = self.stack.pop().expect("active lexical scope");
        for (name, previous) in scope.restore {
            if let Some(declaration) = previous {
                self.visible.insert(name, declaration);
            } else {
                self.visible.remove(&name);
            }
        }
        scope.bindings
    }
}

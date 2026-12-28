use std::collections::HashMap;
use std::sync::Arc;

use arcana_bound::BindingId;
use arcana_syntax::ast::Identifier;

/// Each reference needs one lookup regardless of the nesting depth.
#[derive(Default)]
pub(super) struct Scopes<'ast> {
    visible: HashMap<Arc<str>, Declaration<'ast>>,
    stack: Vec<Scope<'ast>>,
}

struct Declaration<'ast> {
    depth: usize,
    identifier: Identifier<'ast>,
    id: BindingId,
}

struct Scope<'ast> {
    restore: Vec<(Arc<str>, Option<Declaration<'ast>>)>,
}

impl<'ast> Scopes<'ast> {
    pub(super) fn enter(&mut self, count: usize) {
        self.stack.push(Scope {
            restore: Vec::with_capacity(count),
        });
    }

    /// Keep the original declaration visible on a duplicate. Only a
    /// declaration at a shallower depth can be shadowed.
    pub(super) fn insert(
        &mut self,
        name: Arc<str>,
        identifier: Identifier<'ast>,
        id: BindingId,
    ) -> Result<(), Identifier<'ast>> {
        let depth = self.stack.len();
        let scope = self.stack.last_mut().expect("active lexical scope");
        if let Some(first) = self.visible.get(&name)
            && first.depth == depth
        {
            return Err(first.identifier);
        }
        let previous = self.visible.insert(
            name.clone(),
            Declaration {
                depth,
                identifier,
                id,
            },
        );
        scope.restore.push((name, previous));
        Ok(())
    }

    pub(super) fn lookup(&self, name: &str) -> Option<BindingId> {
        self.visible.get(name).map(|declaration| declaration.id)
    }

    pub(super) fn exit(&mut self) {
        let scope = self.stack.pop().expect("active lexical scope");
        for (name, previous) in scope.restore {
            if let Some(declaration) = previous {
                self.visible.insert(name, declaration);
            } else {
                self.visible.remove(&name);
            }
        }
    }
}

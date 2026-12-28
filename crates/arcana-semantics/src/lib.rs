#![doc = include_str!("../README.md")]

mod lower;
mod names;
mod resolve;
mod scopes;

use arcana_bound::Unit;
use arcana_bound::builder::Builder;
use arcana_diagnostics::Diagnostic;
use arcana_syntax::ast::Ast;

use lower::lower;

/// Check an entire parsed unit, including all deferred expressions.
///
/// The result shares the source with the AST. On failure, errors are in
/// source order and no partial unit is returned.
pub fn analyze(ast: &Ast) -> Result<Unit, Vec<Diagnostic>> {
    let mut builder = Builder::new(ast.source());
    let bindings = resolve::check(ast, &mut builder)?;
    let root = lower(ast, &bindings, &mut builder);
    Ok(builder.finish(root))
}

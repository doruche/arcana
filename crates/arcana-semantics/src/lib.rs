#![doc = include_str!("../README.md")]

mod lower;
mod names;
mod resolve;
mod scopes;

use arcana_diagnostics::Diagnostic;
use arcana_ir::Unit;
use arcana_ir::builder::Builder;
use arcana_syntax::ast::Ast;

use lower::lower;
pub use names::normalize as normalize_name;

/// Check an entire parsed unit, including all deferred expressions.
///
/// The result shares the source with the AST. On failure, errors are in
/// source order and no partial unit is returned.
pub fn analyze(ast: &Ast) -> Result<Unit, Vec<Diagnostic>> {
    let mut ir = Builder::new(ast.source());
    let bindings = resolve::check(ast, &mut ir)?;
    let root = lower(ast, &bindings, &mut ir);
    Ok(ir.finish(root))
}

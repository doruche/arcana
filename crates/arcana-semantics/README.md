# arcana-semantics

`analyze(&ast)` checks one complete syntax tree and builds an
[IR unit](../arcana-ir/README.md).
It resolves lexical names and checks all bindings and record fields, even in
unselected branches and unused definitions.
The returned unit keeps the original source alive independently of the AST.

```rust
use arcana_ir::{ExprKind, Unit};
use arcana_parser::Parser;
use arcana_semantics::analyze;
use arcana_source::SourceText;

fn check(input: &str) -> Unit {
    let source = SourceText::new(input);
    let ast = Parser::new(&source).parse().unwrap();
    analyze(&ast).unwrap()
}

let unit = check("x where { x = y, y = 42 }");
let ExprKind::Where { body, ref definitions } = unit[unit.root()].kind else {
    panic!()
};
let ExprKind::Reference(binding) = unit[body].kind else { panic!() };
assert_eq!(binding, definitions[0]);
assert_eq!(unit[binding].name.range, 10..11);
```

## Scope and lowering

Each lambda and `where` introduces a scope.
For a `where`, the analyzer declares every name before visiting the body or
any right-hand side.
The analyzer keeps the nearest binding for each name in a lookup table.
A reference records that binding ID directly.
On leaving the scope, the analyzer restores any shadowed bindings and
removes the other names introduced by that scope.
This resolves forward references, self references and mutual recursion without
visiting a definition at each use.
A lambda's scope ends before the analyzer visits any arguments to a call.

The first walk checks the whole tree and reserves binding IDs.
Each lexical identifier in this tree has a distinct source range.
A temporary table maps those ranges to the binding IDs for declarations
and uses.

After a successful check, a second walk lowers expressions on exit.
A temporary `ExprMap` holds the IR ID for each lowered syntax occurrence.
For example, a call reads the result of its callee and looks up each
argument by its own syntax node.
The order of arguments in the IR comes from the call's argument list.

Each record has its own field uniqueness check.
Field names and selectors use the same Unicode 17.0.0 NFC normalization as
lexical names.
Use `normalize_name` to compare an external spelling with a name in the IR.
The source ranges retain the original spelling.
The analyzer discards grouping nodes and preserves the grouping in the
expression structure.
It leaves source references uninterpreted and never opens a target.

## Diagnostics

A failed analysis returns diagnostics in source order.
Each duplicate points back to the first occurrence in that scope or record.
The analyzer keeps the first declaration visible while checking the remaining
expressions, including every duplicate definition's value.
An error prevents the second walk, so the analyzer never has to construct
expressions with missing or invalid children.

[Static semantics](../../reference/static-semantics.md) ·
[Conformance examples](../../reference/conformance/README.md#static-semantics)

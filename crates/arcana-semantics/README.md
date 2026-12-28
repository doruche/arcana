# arcana-semantics

`analyze(&ast)` checks one complete syntax tree and returns a Bound IR
unit (`arcana_bound::Unit`).
It resolves lexical names and checks all bindings and record fields, even in
unselected branches and unused definitions.
The returned unit keeps the original source alive independently of the AST.

```rust
use arcana_bound::{ExprKind, Unit};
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

Use `arcana_syntax::identifier::normalize` to compare an external spelling
with a binding, field or selector in Bound IR.
The original spelling remains available through the source range.
Source references retain their contents without opening the target.

On failure, `analyze` returns diagnostics in source order.
Each duplicate points to the first occurrence in its scope or record.
A failed analysis produces no partial unit.

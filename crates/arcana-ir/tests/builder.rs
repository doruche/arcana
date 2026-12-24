use arcana_ir::builder::Builder;
use arcana_ir::{BindingKind, ExprKind, Name};
use arcana_source::SourceText;

#[test]
fn recursive_definitions_can_refer_to_their_own_declaration() {
    let source = SourceText::new("x where { x = x }");
    let mut builder = Builder::new(&source);
    let x = builder.declare(Name {
        normalized: "x".into(),
        range: 10..11,
    });
    let body = builder.expression(0..1, ExprKind::Reference(x));
    let value = builder.expression(14..15, ExprKind::Reference(x));
    builder.bind(x, BindingKind::Definition { value });
    let root = builder.expression(
        0..17,
        ExprKind::Where {
            body,
            definitions: vec![x],
        },
    );
    let unit = builder.finish(root);
    assert_eq!(unit.root(), root);
    assert_eq!(unit.text(&unit[root].range), source.as_str());
    assert_eq!(unit.text(&unit[x].name.range), "x");
    assert_eq!(unit[x].kind, BindingKind::Definition { value });
    assert_eq!(unit.bindings().len(), 1);
    assert_eq!(unit.expressions().len(), 3);
}

#[test]
#[should_panic(expected = "incomplete binding")]
fn a_pending_binding_cannot_escape_into_a_unit() {
    let source = SourceText::new("|x| x");
    let mut builder = Builder::new(&source);
    let x = builder.declare(Name {
        normalized: "x".into(),
        range: 1..2,
    });
    let root = builder.expression(4..5, ExprKind::Reference(x));
    builder.finish(root);
}

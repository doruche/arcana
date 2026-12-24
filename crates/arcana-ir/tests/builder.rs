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

#[test]
#[should_panic(expected = "expected parameter")]
fn a_lambda_cannot_claim_a_definition_as_a_parameter() {
    let mut builder = Builder::new(&SourceText::new("|x| x"));
    let x = builder.declare(Name {
        normalized: "x".into(),
        range: 1..2,
    });
    let body = builder.expression(4..5, ExprKind::Reference(x));
    builder.bind(x, BindingKind::Definition { value: body });
    let root = builder.expression(
        0..5,
        ExprKind::Lambda {
            parameters: vec![x],
            body,
        },
    );
    builder.finish(root);
}

#[test]
#[should_panic(expected = "reference outside its scope")]
fn an_argument_cannot_use_a_parameter_from_its_callee() {
    let mut builder = Builder::new(&SourceText::new("(|x| x)(x)"));
    let x = builder.declare(Name {
        normalized: "x".into(),
        range: 2..3,
    });
    builder.bind(x, BindingKind::Parameter);
    // Emit the argument first so that the owner is already known when
    // checking the argument in reverse storage order.
    let argument = builder.expression(8..9, ExprKind::Reference(x));
    let body = builder.expression(5..6, ExprKind::Reference(x));
    let callee = builder.expression(
        1..6,
        ExprKind::Lambda {
            parameters: vec![x],
            body,
        },
    );
    let root = builder.expression(
        0..10,
        ExprKind::Call {
            callee,
            arguments: vec![argument],
        },
    );
    builder.finish(root);
}

#[test]
#[should_panic(expected = "IR parts must follow source order")]
fn reversed_children_are_rejected_even_with_valid_ids() {
    let mut builder = Builder::new(&SourceText::new("[1,2]"));
    let one = builder.expression(1..2, ExprKind::Integer);
    let two = builder.expression(3..4, ExprKind::Integer);
    let root = builder.expression(0..5, ExprKind::List(vec![two, one]));
    builder.finish(root);
}

#[test]
#[should_panic(expected = "IR expression used more than once")]
fn a_shared_binding_does_not_allow_shared_expression_occurrences() {
    let mut builder = Builder::new(&SourceText::new("|x| [x,x]"));
    let x = builder.declare(Name {
        normalized: "x".into(),
        range: 1..2,
    });
    builder.bind(x, BindingKind::Parameter);
    let read = builder.expression(5..6, ExprKind::Reference(x));
    let body = builder.expression(4..9, ExprKind::List(vec![read, read]));
    let root = builder.expression(
        0..9,
        ExprKind::Lambda {
            parameters: vec![x],
            body,
        },
    );
    builder.finish(root);
}

use arcana_ir::builder::Builder;
use arcana_ir::{BindingKind, Captures, ExprKind, Name};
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
    assert_eq!(unit.captures(root), Captures::None);
    assert_eq!(unit.captures(value), Captures::One(x));
    assert_eq!(unit.captures(body), Captures::One(x));
    assert_eq!(unit.binding_position(x).owner, root);
    assert_eq!(unit.binding_position(x).index, 0);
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

#[test]
fn positions_and_free_references_are_independent_of_emission_order() {
    let mut builder = Builder::new(&SourceText::new("|x,y| [|z| x, y, |w| w]"));
    let mut param = |name: &str, i| {
        let id = builder.declare(Name {
            normalized: name.into(),
            range: i..i + 1,
        });
        builder.bind(id, BindingKind::Parameter);
        id
    };
    let y = param("y", 3);
    let w = param("w", 18);
    let z = param("z", 8);
    let x = param("x", 1);

    let read_w = builder.expression(21..22, ExprKind::Reference(w));
    let read_x = builder.expression(11..12, ExprKind::Reference(x));
    let read_y = builder.expression(14..15, ExprKind::Reference(y));
    let inner = builder.expression(
        17..22,
        ExprKind::Lambda {
            parameters: vec![w],
            body: read_w,
        },
    );
    let capture = builder.expression(
        7..12,
        ExprKind::Lambda {
            parameters: vec![z],
            body: read_x,
        },
    );
    let body = builder.expression(6..23, ExprKind::List(vec![capture, read_y, inner]));
    let outer = builder.expression(
        0..23,
        ExprKind::Lambda {
            parameters: vec![x, y],
            body,
        },
    );
    let unit = builder.finish(outer);
    for (id, owner, index) in [(x, outer, 0), (y, outer, 1), (z, capture, 0), (w, inner, 0)] {
        let p = unit.binding_position(id);
        assert_eq!((p.owner, p.index), (owner, index));
    }
    assert_eq!(unit.captures(outer), Captures::None);
    assert_eq!(unit.captures(inner), Captures::None);
    assert_eq!(unit.captures(capture), Captures::One(x));
    assert_eq!(unit.captures(body), Captures::Multiple);
    assert_eq!(unit.captures(read_w), Captures::One(w));
    assert_eq!(unit.captures(read_x), Captures::One(x));
    assert_eq!(unit.captures(read_y), Captures::One(y));
}

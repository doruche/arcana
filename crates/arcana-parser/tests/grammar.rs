use arcana_parser::Parser;
use arcana_source::SourceText;
use arcana_syntax::ast::{BinaryOp, Expr, ExprKind, UnaryOp};

fn parse(input: &str) -> Expr {
    Parser::new(&SourceText::new(input)).parse().unwrap()
}

#[test]
fn non_associative_groups_and_prefix_binding() {
    for (input, range) in [("a < b <= c", 6..8), ("true == true != false", 13..15)] {
        let err = Parser::new(&SourceText::new(input)).parse().unwrap_err();
        assert_eq!(err.range, range);
    }
    for input in [
        "(a < b) <= c",
        "a < (b <= c)",
        "a < b == c < d",
        "a < b where {} < c",
    ] {
        parse(input);
    }
    let ExprKind::Binary {
        op: BinaryOp::And,
        left,
        ..
    } = parse("not 1 == 2 and true").kind
    else {
        panic!()
    };
    let ExprKind::Prefix {
        op: UnaryOp::Not,
        operand,
    } = left.kind
    else {
        panic!()
    };
    assert!(matches!(
        operand.kind,
        ExprKind::Binary {
            op: BinaryOp::Equal,
            ..
        }
    ));
}

#[test]
fn lambda_and_conditional_scope_boundaries() {
    let input = "| 城市, | if p then a where {} else b or c where { p = true, } where {}";
    let ExprKind::Where { body, definitions } = parse(input).kind else {
        panic!()
    };
    assert!(definitions.is_empty());
    let ExprKind::Where { body, definitions } = body.kind else {
        panic!()
    };
    assert_eq!(&input[definitions[0].name.clone()], "p");
    let ExprKind::Lambda { parameters, body } = body.kind else {
        panic!()
    };
    assert_eq!(&input[parameters[0].clone()], "城市");
    let ExprKind::If {
        consequent,
        alternative,
        ..
    } = body.kind
    else {
        panic!()
    };
    assert!(matches!(consequent.kind, ExprKind::Where { .. }));
    assert!(matches!(
        alternative.kind,
        ExprKind::Binary {
            op: BinaryOp::Or,
            ..
        }
    ));
    for input in ["|| x", "| | x", "|\r\n| x"] {
        assert!(
            matches!(parse(input).kind, ExprKind::Lambda { parameters, .. } if parameters.is_empty())
        );
    }
}

#[test]
fn postfix_chain_and_raw_reference_ranges() {
    let input = "\u{feff} f(<>)(<=猫!\n.>,).items[<std/io.arc>]";
    let expr = parse(input);
    assert_eq!(expr.range, 4..input.len());
    let ExprKind::Index { collection, index } = expr.kind else {
        panic!()
    };
    let ExprKind::SourceRef { content } = index.kind else {
        panic!()
    };
    assert_eq!(&input[content], "std/io.arc");
    let ExprKind::FieldAccess { record, name } = collection.kind else {
        panic!()
    };
    assert_eq!(&input[name], "items");
    let ExprKind::Call { callee, arguments } = record.kind else {
        panic!()
    };
    let ExprKind::SourceRef { content } = &arguments[0].kind else {
        panic!()
    };
    assert_eq!(&input[content.clone()], "=猫!\n.");
    let ExprKind::Call { arguments, .. } = callee.kind else {
        panic!()
    };
    assert!(matches!(&arguments[0].kind, ExprKind::SourceRef { content } if content.is_empty()));
    assert!(
        matches!(parse("x <= <=foo>").kind, ExprKind::Binary { op: BinaryOp::LessEqual, right, .. } if matches!(right.kind, ExprKind::SourceRef { .. }))
    );
}

#[test]
fn ordered_members_keep_original_spellings_and_duplicates() {
    let input = "{ 城市: [1, 2,], 城市: null, }";
    let ExprKind::Record(fields) = parse(input).kind else {
        panic!()
    };
    assert_eq!(fields.len(), 2);
    assert_eq!(
        &input[fields[0].name.clone()],
        &input[fields[1].name.clone()]
    );
    assert!(matches!(&fields[0].value.kind, ExprKind::List(items) if items.len() == 2));
    assert_eq!(fields[1].value.kind, ExprKind::Null);
}

#[test]
fn errors_point_to_the_offending_token_or_original_eof() {
    for (input, range) in [
        ("{ if: 0 }", 2..4),
        ("r.if", 2..4),
        ("x = 1", 2..3),
        ("[1\n 2]", 4..5),
        ("if x then y ", 12..12),
        ("\u{feff}(城市 \n", 12..12),
        ("", 0..0),
        ("|,| 1", 1..2),
        ("a[ ]", 3..4),
        ("a < <猫", 4..8),
        ("[!]", 1..2),
    ] {
        let err = Parser::new(&SourceText::new(input)).parse().unwrap_err();
        assert_eq!(err.range, range, "{input:?}: {}", err.message);
    }
}

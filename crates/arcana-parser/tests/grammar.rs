use arcana_parser::Parser;
use arcana_source::SourceText;
use arcana_syntax::ast::{Ast, ExprKind};
use arcana_syntax::{BinaryOp, UnaryOp};

fn parse(source: &SourceText) -> Ast {
    Parser::new(source).parse().unwrap()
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
        parse(&SourceText::new(input));
    }
    let source = SourceText::new("not 1 == 2 and true");
    let ast = parse(&source);
    let ExprKind::Binary {
        op: BinaryOp::And,
        left,
        ..
    } = ast.root().kind()
    else {
        panic!()
    };
    let ExprKind::Prefix {
        op: UnaryOp::Not,
        operand,
    } = left.kind()
    else {
        panic!()
    };
    assert!(matches!(
        operand.kind(),
        ExprKind::Binary {
            op: BinaryOp::Equal,
            ..
        }
    ));
}

#[test]
fn lambda_and_conditional_scope_boundaries() {
    let input = "| 城市, | if p then a where {} else b or c where { p = true, } where {}";
    let source = SourceText::new(input);
    let ast = parse(&source);
    let ExprKind::Where { body, definitions } = ast.root().kind() else {
        panic!()
    };
    assert_eq!(definitions.len(), 0);
    let ExprKind::Where {
        body,
        mut definitions,
    } = body.kind()
    else {
        panic!()
    };
    let definition = definitions.next().unwrap();
    assert_eq!(definition.name().text(), "p");
    assert!(matches!(definition.value().kind(), ExprKind::Boolean(true)));
    let ExprKind::Lambda {
        mut parameters,
        body,
    } = body.kind()
    else {
        panic!()
    };
    let parameter = parameters.next().unwrap();
    assert_eq!(parameter.text(), "城市");
    assert_eq!(parameter.range(), 2..8);
    let ExprKind::If {
        consequent,
        alternative,
        ..
    } = body.kind()
    else {
        panic!()
    };
    assert!(matches!(consequent.kind(), ExprKind::Where { .. }));
    assert!(matches!(
        alternative.kind(),
        ExprKind::Binary {
            op: BinaryOp::Or,
            ..
        }
    ));
    for input in ["|| x", "| | x", "|\r\n| x"] {
        let source = SourceText::new(input);
        let ast = parse(&source);
        let ExprKind::Lambda { parameters, .. } = ast.root().kind() else {
            panic!()
        };
        assert_eq!(parameters.len(), 0);
    }
}

#[test]
fn postfix_chain_and_raw_reference_ranges() {
    let input = "\u{feff} f(<>)(<=猫!\n.>,).items[<std/io.arc>]";
    let source = SourceText::new(input);
    let ast = parse(&source);
    let expr = ast.root();
    assert_eq!(expr.range(), 4..input.len());
    let ExprKind::Index { collection, index } = expr.kind() else {
        panic!()
    };
    let ExprKind::SourceRef(reference) = index.kind() else {
        panic!()
    };
    assert_eq!(reference.content(), "std/io.arc");
    assert_eq!(reference.text(), "<std/io.arc>");
    assert_eq!(reference.range(), index.range());
    assert_eq!(
        reference.content_range(),
        index.range().start + 1..index.range().end - 1
    );
    let ExprKind::FieldAccess { record, name } = collection.kind() else {
        panic!()
    };
    assert_eq!(name.text(), "items");
    let ExprKind::Call {
        callee,
        mut arguments,
    } = record.kind()
    else {
        panic!()
    };
    let ExprKind::SourceRef(reference) = arguments.next().unwrap().kind() else {
        panic!()
    };
    assert_eq!(reference.content(), "=猫!\n.");
    let ExprKind::Call { mut arguments, .. } = callee.kind() else {
        panic!()
    };
    let ExprKind::SourceRef(empty) = arguments.next().unwrap().kind() else {
        panic!()
    };
    assert_eq!(empty.text(), "<>");
    assert!(empty.content().is_empty());
    assert!(empty.content_range().is_empty());

    let source = SourceText::new("x <= <=foo>");
    let ast = parse(&source);
    let ExprKind::Binary {
        op: BinaryOp::LessEqual,
        right,
        ..
    } = ast.root().kind()
    else {
        panic!()
    };
    assert!(matches!(right.kind(), ExprKind::SourceRef(_)));
}

#[test]
fn ordered_members_keep_original_spellings_and_duplicates() {
    let input = "{ 城市: [1, 2,], 城市: null, }";
    let source = SourceText::new(input);
    let ast = parse(&source);
    let ExprKind::Record(mut fields) = ast.root().kind() else {
        panic!()
    };
    assert_eq!(fields.len(), 2);
    let first = fields.next().unwrap();
    let second = fields.next().unwrap();
    assert_eq!(first.name().text(), "城市");
    assert_eq!(first.name().text(), second.name().text());
    assert_ne!(first.name().range(), second.name().range());
    let ExprKind::List(items) = first.value().kind() else {
        panic!()
    };
    assert_eq!(items.len(), 2);
    assert!(items.map(|expr| expr.text()).eq(["1", "2"]));
    assert!(matches!(second.value().kind(), ExprKind::Null));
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

#[test]
fn views_borrow_original_spellings_across_nested_expressions() {
    let source = SourceText::new("\u{feff} (e\u{301} // add\n + \"\\u{41}\") // trailing");
    let ast = parse(&source);
    assert!(std::ptr::eq(ast.source().as_str(), source.as_str()));
    let root = ast.root();
    assert_eq!(root.text(), "(e\u{301} // add\n + \"\\u{41}\")");
    let ExprKind::Group(inner) = root.kind() else {
        panic!()
    };
    let ExprKind::Binary { left, right, .. } = inner.kind() else {
        panic!()
    };
    let ExprKind::Identifier(name) = left.kind() else {
        panic!()
    };
    assert_eq!(name.range(), left.range());
    assert_eq!(name.text(), "e\u{301}");
    assert!(std::ptr::eq(name.text(), &source.as_str()[5..8]));
    assert!(matches!(right.kind(), ExprKind::String(value) if &*value == "A"));
    assert_eq!(right.text(), r#""\u{41}""#);
    assert!(!format!("{ast:?}").contains("trailing"));
}

#[test]
fn string_values_survive_lookahead_and_keep_the_original_spelling() {
    let source = SourceText::new(
        r#"["\u{732B}\n", "e\u{301}", "", """
        // cat
          猫
        """]"#,
    );
    let ast = parse(&source);
    let ExprKind::List(items) = ast.root().kind() else {
        panic!()
    };
    let mut values = Vec::new();
    for expr in items {
        let ExprKind::String(value) = expr.kind() else {
            panic!()
        };
        let ExprKind::String(again) = expr.kind() else {
            panic!()
        };
        assert!(std::sync::Arc::ptr_eq(&value, &again));
        values.push((value, expr.text()));
    }
    assert_eq!(values[0].1, r#""\u{732B}\n""#);
    assert_eq!(values[1].1, r#""e\u{301}""#);
    assert!(
        values
            .iter()
            .map(|(v, _)| &**v)
            .eq(["猫\n", "e\u{301}", "", "// cat\n  猫"])
    );
}

#[test]
fn comma_separated_forms_share_the_same_member_boundaries() {
    for input in [
        "[]",
        "[1, 2,]",
        "{}",
        "{ a: 1, b: 2, }",
        "f()",
        "f(1, 2,)",
        "| | x where {}",
        "|x,y,| x",
        "x where { x = 1, y = 2, }",
    ] {
        parse(&SourceText::new(input));
    }
    for input in [
        "[,]",
        "[1,,]",
        "{,}",
        "{x: 1 y: 2}",
        "f(,)",
        "f(1,,2)",
        "|,| 1",
        "|x y| x",
        "x where {,}",
        "x where {x = 1 y = 2}",
    ] {
        assert!(
            Parser::new(&SourceText::new(input)).parse().is_err(),
            "{input}"
        );
    }
}

#[test]
fn walk_enters_and_exits_children_in_source_order() {
    use arcana_syntax::ast::Event;
    let input = "f(x) where { f = |a| a, x = 1 }";
    let source = SourceText::new(input);
    let ast = parse(&source);
    let events: Vec<_> = ast
        .walk()
        .map(|event| match event {
            Event::Enter(expr) => ('+', expr.text()),
            Event::Exit(expr) => ('-', expr.text()),
        })
        .collect();
    assert_eq!(
        events,
        [
            ('+', input),
            ('+', "f(x)"),
            ('+', "f"),
            ('-', "f"),
            ('+', "x"),
            ('-', "x"),
            ('-', "f(x)"),
            ('+', "|a| a"),
            ('+', "a"),
            ('-', "a"),
            ('-', "|a| a"),
            ('+', "1"),
            ('-', "1"),
            ('-', input),
        ]
    );
}

#[test]
fn conformance_multiline_string_ignores_line_ending_conventions() {
    let example = r#"[
    """
    a\nb
      c

    // d
    """, // first element
    "a\nb\n  c\n\n// d",
]"#;
    for ending in ["\n", "\r", "\r\n"] {
        let input = example.replace('\n', ending);
        let source = SourceText::new(&input);
        let ast = parse(&source);
        let ExprKind::List(items) = ast.root().kind() else {
            panic!()
        };
        assert_eq!(items.len(), 2);
        for item in items {
            let ExprKind::String(value) = item.kind() else {
                panic!()
            };
            assert_eq!(&*value, "a\nb\n  c\n\n// d");
        }
        for prefix in ["   ", "\t"] {
            let bad = input.replacen("    a", &format!("{prefix}a"), 1);
            let start = bad.find(&format!("{prefix}a")).unwrap();
            let error = Parser::new(&SourceText::new(&bad)).parse().unwrap_err();
            assert_eq!(error.range, start..start + prefix.len());
        }
    }
}

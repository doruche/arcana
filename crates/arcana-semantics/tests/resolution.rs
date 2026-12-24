use arcana_diagnostics::Diagnostic;
use arcana_ir::{BindingId, BindingKind, ExprId, ExprKind, Unit};
use arcana_parser::Parser;
use arcana_semantics::analyze;
use arcana_source::SourceText;

fn check<'src>(source: &'src SourceText<'_>) -> Unit<'src> {
    let ast = Parser::new(source).parse().unwrap();
    analyze(&ast).unwrap()
}

fn errors(input: &str) -> Vec<Diagnostic> {
    let source = SourceText::new(input);
    let ast = Parser::new(&source).parse().unwrap();
    analyze(&ast).unwrap_err()
}

fn reference(unit: &Unit<'_>, id: ExprId) -> BindingId {
    let ExprKind::Reference(binding) = unit[id].kind else {
        panic!("expected a reference, got {:?}", unit[id]);
    };
    binding
}

fn value(unit: &Unit<'_>, id: BindingId) -> ExprId {
    let BindingKind::Definition { value } = unit[id].kind else {
        panic!("expected a definition, got {:?}", unit[id]);
    };
    value
}

#[test]
fn lambda_body_captures_outer_bindings_and_arguments_keep_the_callers_scope() {
    let source = SourceText::new("(|x| [x, y])(x) where { y = x, x = 1 }");
    let unit = check(&source);
    assert!(std::ptr::eq(unit.source(), &source));
    let ExprKind::Where { body, definitions } = &unit[unit.root()].kind else {
        panic!()
    };
    let &[y, x] = definitions.as_slice() else {
        panic!()
    };
    assert_eq!(&*unit[y].name.normalized, "y");
    assert_eq!(&*unit[x].name.normalized, "x");
    assert_eq!(reference(&unit, value(&unit, y)), x);
    let ExprKind::Call { callee, arguments } = &unit[*body].kind else {
        panic!()
    };
    assert_eq!(reference(&unit, arguments[0]), x);
    let ExprKind::Lambda { parameters, body } = &unit[*callee].kind else {
        panic!()
    };
    let &[parameter] = parameters.as_slice() else {
        panic!()
    };
    assert_ne!(parameter, x);
    assert_eq!(unit[parameter].kind, BindingKind::Parameter);
    assert_eq!(unit[parameter].name.range, 2..3);
    let ExprKind::List(items) = &unit[*body].kind else {
        panic!()
    };
    assert_eq!(reference(&unit, items[0]), parameter);
    assert_eq!(reference(&unit, items[1]), y);
    assert_eq!(unit.bindings().len(), 3);
}

#[test]
fn self_and_forward_references_resolve_inside_the_whole_block() {
    let source = SourceText::new("a where { a = b, b = a, c = c }");
    let unit = check(&source);
    let ExprKind::Where { body, definitions } = &unit[unit.root()].kind else {
        panic!()
    };
    let &[a, b, c] = definitions.as_slice() else {
        panic!()
    };
    assert_eq!(reference(&unit, *body), a);
    for (from, to) in [(a, b), (b, a), (c, c)] {
        assert_eq!(reference(&unit, value(&unit, from)), to);
    }
}

#[test]
fn chained_where_blocks_nest_and_shadow_even_inside_their_own_definitions() {
    let source = SourceText::new("x where { x = x + y } where { x = 1, y = 2 }");
    let unit = check(&source);
    let ExprKind::Where { body, definitions } = &unit[unit.root()].kind else {
        panic!()
    };
    let &[outer_x, y] = definitions.as_slice() else {
        panic!()
    };
    let ExprKind::Where { body, definitions } = &unit[*body].kind else {
        panic!()
    };
    let x = definitions[0];
    assert_ne!(x, outer_x);
    assert_eq!(reference(&unit, *body), x);
    let ExprKind::Binary { left, right, .. } = unit[value(&unit, x)].kind else {
        panic!()
    };
    assert_eq!(reference(&unit, left), x);
    assert_eq!(reference(&unit, right), y);
}

#[test]
fn scopes_end_at_the_body_even_after_an_error() {
    for (input, missing) in [
        ("(|x| x)(x)", vec!["x"]),
        ("[x where { x = 1 }, x]", vec!["x"]),
        ("|x| x where { y = x }", vec!["x"]),
        ("if true then y else (y where { y = 1 })", vec!["y"]),
        (
            "[|x| missing, x, (a where { a = bad }), a]",
            vec!["missing", "x", "bad", "a"],
        ),
        ("{ x: 1, y: x }", vec!["x"]),
    ] {
        let actual: Vec<_> = errors(input).into_iter().map(|e| &input[e.range]).collect();
        assert_eq!(actual, missing, "{input}");
    }
}

#[test]
fn nfc_resolution_preserves_each_original_occurrence() {
    let source = SourceText::new("\u{feff} [é, |é| e\u{301}, e\u{301}] where { e\u{301} = 1 }");
    let unit = check(&source);
    let ExprKind::Where { body, definitions } = &unit[unit.root()].kind else {
        panic!()
    };
    let outer = definitions[0];
    assert_eq!(unit.text(&unit[outer].name.range), "e\u{301}");
    assert_eq!(&*unit[outer].name.normalized, "é");
    let ExprKind::List(items) = &unit[*body].kind else {
        panic!()
    };
    assert_eq!(unit[items[0]].range, 5..7);
    assert_eq!(unit.text(&unit[items[2]].range), "e\u{301}");
    assert_eq!(reference(&unit, items[0]), outer);
    assert_eq!(reference(&unit, items[2]), outer);
    let ExprKind::Lambda { parameters, body } = &unit[items[1]].kind else {
        panic!()
    };
    assert_ne!(parameters[0], outer);
    assert_eq!(reference(&unit, *body), parameters[0]);
    // Canonical composition includes Hangul. Compatibility and case folding
    // would incorrectly conflate the three names in the second example.
    check(&SourceText::new("가 where { \u{1100}\u{1161} = 1 }"));
    check(&SourceText::new("|Ａ, A, a| [Ａ, A, a]"));
}

#[test]
fn each_duplicate_reports_the_first_original_spelling_in_its_own_scope() {
    for (input, role) in [
        ("1 where { é = 1, e\u{301} = 2 }", "definition"),
        ("|é, e\u{301}| 1", "parameter"),
        ("{ é: 1, e\u{301}: 2 }", "field"),
    ] {
        let first = input.find('é').unwrap();
        let second = input.find("e\u{301}").unwrap();
        let expected =
            Diagnostic::error(format!("duplicate {role} 'e\u{301}'"), second..second + 3)
                .with_note(format!("first {role} 'é' is here"), first..first + 2);
        assert_eq!(errors(input), [expected]);
    }

    let repeated = errors("(|x, x, x| x) where { x = 1 }");
    assert_eq!(repeated.len(), 2);
    assert_eq!(repeated[0].range, 5..6);
    assert_eq!(repeated[1].range, 8..9);
    for error in repeated {
        assert_eq!(error.notes[0].range, 2..3);
    }
}

#[test]
fn semantic_errors_cover_all_siblings_in_source_order() {
    let input = "if a then b(c) else d[e] where { x = f + g, x = { k: h, k: i } }";
    let errors = errors(input);
    let names: Vec<_> = errors.iter().map(|e| &input[e.range.clone()]).collect();
    assert_eq!(
        names,
        ["a", "b", "c", "d", "e", "f", "g", "x", "h", "k", "i"]
    );
    assert!(
        errors
            .windows(2)
            .all(|pair| pair[0].range.start < pair[1].range.start)
    );
    assert_eq!(errors[7].message, "duplicate definition 'x'");
    assert_eq!(errors[9].message, "duplicate field 'k'");
    for (i, error) in errors.iter().enumerate() {
        if i != 7 && i != 9 {
            assert_eq!(error.message, format!("unbound name '{}'", names[i]));
            assert!(error.notes.is_empty());
        }
    }
}

#[test]
fn deep_shadowing_restores_outer_bindings_for_siblings() {
    let count = 8_000;
    let input = format!("|x| [{}x{}, x]", "(|x| ".repeat(count), ")".repeat(count));
    let source = SourceText::new(&input);
    let unit = check(&source);
    let ExprKind::Lambda { parameters, body } = &unit[unit.root()].kind else {
        panic!()
    };
    let outer = parameters[0];
    let ExprKind::List(items) = &unit[*body].kind else {
        panic!()
    };
    let mut nested = items[0];
    let mut inner = outer;
    for _ in 0..count {
        let ExprKind::Lambda { parameters, body } = &unit[nested].kind else {
            panic!()
        };
        inner = parameters[0];
        nested = *body;
    }
    assert_ne!(inner, outer);
    assert_eq!(reference(&unit, nested), inner);
    assert_eq!(reference(&unit, items[1]), outer);
    assert_eq!(unit.bindings().len(), count + 1);
}

#[test]
fn resolve_outer_names_through_deep_empty_scopes_without_recursion() {
    let count = 10_000;
    let input = format!("|x| {}[{}]", "|| ".repeat(count), "x,".repeat(count));
    let source = SourceText::new(&input);
    let unit = check(&source);
    let (outer, _) = unit.bindings().next().unwrap();
    let uses = unit
        .expressions()
        .filter(|(_, expr)| matches!(expr.kind, ExprKind::Reference(binding) if binding == outer));
    assert_eq!(uses.count(), count);
}

#[test]
fn a_duplicate_does_not_hide_errors_or_escape_into_adjacent_scopes() {
    let input = "[|x, x| a, x, x where { x = b, x = c }, x, { y: d, y: e }]";
    let actual: Vec<_> = errors(input).into_iter().map(|e| e.message).collect();
    assert_eq!(
        actual,
        [
            "duplicate parameter 'x'",
            "unbound name 'a'",
            "unbound name 'x'",
            "unbound name 'b'",
            "duplicate definition 'x'",
            "unbound name 'c'",
            "unbound name 'x'",
            "unbound name 'd'",
            "duplicate field 'y'",
            "unbound name 'e'",
        ]
    );
}

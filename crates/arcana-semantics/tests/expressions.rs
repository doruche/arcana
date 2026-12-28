use std::sync::Arc;

use arcana_bound::{BinaryOp, BindingKind, ExprId, ExprKind, UnaryOp, Unit};
use arcana_parser::Parser;
use arcana_semantics::analyze;
use arcana_source::SourceText;
use arcana_syntax::ast;

fn check(source: &SourceText) -> Unit {
    let ast = Parser::new(source).parse().unwrap();
    analyze(&ast).unwrap()
}

#[test]
fn units_retain_their_own_input_buffers_after_parsing_and_analysis() {
    fn load(input: Vec<u8>) -> Unit {
        let start = input.as_ptr();
        let source = SourceText::from_bytes(input).unwrap();
        let ast = Parser::new(&source).parse().unwrap();
        drop(source);
        let unit = analyze(&ast).unwrap();
        assert_eq!(unit.source().as_str().as_ptr(), start);
        unit
    }

    let first = load("\u{feff}[001,\r\n<猫>]".as_bytes().to_vec());
    let second = load("\u{feff}[123,\r\n<犬>]".as_bytes().to_vec());
    for (unit, digits, target) in [(first, "001", "猫"), (second, "123", "犬")] {
        let ExprKind::List(items) = &unit[unit.root()].kind else {
            panic!()
        };
        assert_eq!(unit.text(&unit[items[0]].range), digits);
        let ExprKind::SourceRef { content_range } = &unit[items[1]].kind else {
            panic!()
        };
        assert_eq!(unit.text(content_range), target);
        let position = unit.source().position(content_range.start).unwrap();
        assert_eq!((position.line, position.column), (2, 2));
    }
}

#[test]
fn a_call_keeps_each_parameter_and_argument_in_its_own_position() {
    let source = SourceText::new("(|z, a, m| [m, z, a])(1, (2 + 3), 1)");
    let unit = check(&source);
    let ExprKind::Call { callee, arguments } = &unit[unit.root()].kind else {
        panic!()
    };
    let ExprKind::Lambda { parameters, body } = &unit[*callee].kind else {
        panic!()
    };
    let ExprKind::List(items) = &unit[*body].kind else {
        panic!()
    };
    let names: Vec<_> = parameters
        .iter()
        .map(|&p| unit.text(&unit[p].name.range))
        .collect();
    assert_eq!(names, ["z", "a", "m"]);
    assert_eq!(items.len(), 3);
    for (&item, index) in items.iter().zip([2, 0, 1]) {
        assert!(matches!(unit[item].kind, ExprKind::Reference(id) if id == parameters[index]));
    }
    // Even the identical arguments must retain their own source occurrences.
    let ranges: Vec<_> = arguments.iter().map(|&id| unit[id].range.clone()).collect();
    assert_eq!(ranges, [22..23, 26..31, 34..35]);
}

#[test]
fn records_and_definitions_pair_names_with_their_own_values_in_source_order() {
    let source = SourceText::new("{ z: (b), a: x, m: y } where { x = 5, y = x + 1, b = [y] }");
    let unit = check(&source);
    let text = |id: ExprId| unit.text(&unit[id].range);
    let ExprKind::Where { body, definitions } = &unit[unit.root()].kind else {
        panic!()
    };
    let ExprKind::Record(fields) = &unit[*body].kind else {
        panic!()
    };
    let pairs: Vec<_> = fields
        .iter()
        .map(|field| (unit.text(&field.name.range), text(field.value)))
        .collect();
    assert_eq!(pairs, [("z", "b"), ("a", "x"), ("m", "y")]);
    let pairs: Vec<_> = definitions
        .iter()
        .map(|&id| {
            let BindingKind::Definition { value } = unit[id].kind else {
                panic!()
            };
            (unit.text(&unit[id].name.range), text(value))
        })
        .collect();
    assert_eq!(pairs, [("x", "5"), ("y", "x + 1"), ("b", "[y]")]);
}

#[test]
fn retain_arbitrary_length_decimal_digits_and_prefix_negation() {
    let big = "9".repeat(100_000);
    let input = format!("[-00042, {big}]");
    let source = SourceText::new(&input);
    let unit = check(&source);
    let ExprKind::List(items) = &unit[unit.root()].kind else {
        panic!()
    };
    let ExprKind::Prefix {
        op: UnaryOp::Negate,
        operand,
    } = unit[items[0]].kind
    else {
        panic!()
    };
    assert!(matches!(unit[operand].kind, ExprKind::Integer));
    assert_eq!(unit.text(&unit[operand].range), "00042");
    assert!(matches!(unit[items[1]].kind, ExprKind::Integer));
    assert_eq!(unit.text(&unit[items[1]].range), big);
}

#[test]
fn grouping_is_elided_without_losing_occurrence_ranges() {
    let source = SourceText::new("\u{feff} (((x))) where { x = ((< \r\n猫//a >)) }");
    let unit = check(&source);
    assert_eq!(unit.expressions().len(), 3);
    let ExprKind::Where { body, .. } = unit[unit.root()].kind else {
        panic!()
    };
    assert_eq!(unit.text(&unit[body].range), "x");
    let (_, target) = unit
        .expressions()
        .find(|(_, expr)| matches!(expr.kind, ExprKind::SourceRef { .. }))
        .unwrap();
    let ExprKind::SourceRef { ref content_range } = target.kind else {
        panic!()
    };
    assert_eq!(unit.text(content_range), " \r\n猫//a ");
    assert_eq!(unit.text(&target.range), "< \r\n猫//a >");
    assert_eq!(*content_range, target.range.start + 1..target.range.end - 1);
}

#[test]
fn record_keys_and_selectors_are_normalized_separately_from_lexical_names() {
    let source = SourceText::new("{ z: { z: null }, e\u{301}: true }.e\u{301}");
    let unit = check(&source);
    assert_eq!(unit.bindings().len(), 0);
    let ExprKind::FieldAccess { record, name } = &unit[unit.root()].kind else {
        panic!()
    };
    let ExprKind::Record(fields) = &unit[*record].kind else {
        panic!()
    };
    assert_eq!(&*fields[0].name.normalized, "z");
    assert_eq!(&*fields[1].name.normalized, "é");
    assert_eq!(fields[1].name.normalized, name.normalized);
    assert_ne!(fields[1].name.range, name.range);
    assert_eq!(unit.text(&fields[1].name.range), "e\u{301}");
    assert_eq!(unit.text(&name.range), "e\u{301}");
    assert!(matches!(
        unit[fields[1].value].kind,
        ExprKind::Boolean(true)
    ));
}

#[test]
fn ir_and_syntax_share_the_decoded_string_without_normalizing_it() {
    let source = SourceText::new(r#""e\u{301}\0""#);
    let tree = Parser::new(&source).parse().unwrap();
    let ast::ExprKind::String(decoded) = tree.root().kind() else {
        panic!()
    };
    let unit = analyze(&tree).unwrap();
    drop(tree);
    let ExprKind::String(value) = &unit[unit.root()].kind else {
        panic!()
    };
    assert!(Arc::ptr_eq(value, &decoded));
    assert_eq!(&**value, "e\u{301}\0");
    assert_eq!(unit.text(&unit[unit.root()].range), source.as_str());
}

#[test]
fn construction_and_call_sites_remain_distinct_with_shared_lexical_references() {
    let source = SourceText::new("[arcanum 1, arcanum 1, f(), f()] where { f = || arcanum 1 }");
    let unit = check(&source);
    let ExprKind::Where {
        body,
        ref definitions,
    } = unit[unit.root()].kind
    else {
        panic!()
    };
    let ExprKind::List(items) = &unit[body].kind else {
        panic!()
    };
    assert_ne!(items[0], items[1]);
    assert_ne!(items[2], items[3]);
    for &id in &items[0..2] {
        assert!(matches!(
            unit[id].kind,
            ExprKind::Prefix {
                op: UnaryOp::Arcanum,
                ..
            }
        ));
    }
    for &id in &items[2..] {
        let ExprKind::Call {
            callee,
            ref arguments,
        } = unit[id].kind
        else {
            panic!()
        };
        assert!(arguments.is_empty());
        assert!(matches!(unit[callee].kind, ExprKind::Reference(f) if f == definitions[0]));
    }
}

#[test]
fn branching_short_circuit_and_postfix_operations_keep_their_operands() {
    let source = SourceText::new(
        "if false and true then null else (decipher a).z[0] where { a = arcanum {} }",
    );
    let unit = check(&source);
    let ExprKind::Where { body, .. } = unit[unit.root()].kind else {
        panic!()
    };
    let ExprKind::If {
        condition,
        consequent,
        alternative,
    } = unit[body].kind
    else {
        panic!()
    };
    let ExprKind::Binary {
        op: BinaryOp::And,
        left,
        right,
    } = unit[condition].kind
    else {
        panic!()
    };
    assert!(matches!(unit[left].kind, ExprKind::Boolean(false)));
    assert!(matches!(unit[right].kind, ExprKind::Boolean(true)));
    assert!(matches!(unit[consequent].kind, ExprKind::Null));
    let ExprKind::Index { collection, index } = unit[alternative].kind else {
        panic!()
    };
    assert!(matches!(unit[index].kind, ExprKind::Integer));
    assert_eq!(unit.text(&unit[index].range), "0");
    let ExprKind::FieldAccess { record, ref name } = unit[collection].kind else {
        panic!()
    };
    assert_eq!(&*name.normalized, "z");
    assert!(matches!(
        unit[record].kind,
        ExprKind::Prefix {
            op: UnaryOp::Decipher,
            ..
        }
    ));
}

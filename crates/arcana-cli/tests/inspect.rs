//! Follow the labels printed for these examples independently of IR storage order.

pub mod support;

use std::collections::{HashMap, HashSet};

fn inspect(stage: &str, source: &str) -> String {
    let mut cli = support::cli(&["inspect", stage, "-"]);
    let (out, err) = support::checked(&mut cli, source.as_bytes(), 0);
    assert!(err.is_empty());
    out
}

// The examples below have distinct source ranges. Look up a row by range
// and use its actual label when checking links from other rows.
fn rows(text: &str) -> HashMap<&str, (&str, &str)> {
    let mut labels = HashSet::new();
    let mut rows = HashMap::new();
    for line in text.lines().skip(1) {
        let (label, rest) = line.split_once('\t').unwrap();
        let (range, description) = rest.split_once('\t').unwrap();
        assert!(labels.insert(label), "{line}");
        assert!(rows.insert(range, (label, description)).is_none(), "{line}");
    }
    rows
}

#[test]
fn tokens_and_syntax_agree_on_contextual_spelling() {
    let source = "城市 <= <=猫>";
    assert_eq!(
        inspect("tokens", source),
        "0..6\tIdentifier\t\"城市\"\n7..9\tLtEq\t\"<=\"\n10..16\tSourceRef\t\"<=猫>\"\n"
    );
    let text = inspect("ast", source);
    let ast = rows(&text);
    let (left, name) = ast["0..6"];
    let (right, reference) = ast["10..16"];
    let (root, operation) = ast["0..16"];
    assert_eq!(ast.len(), 3);
    assert_eq!(name, r#"Identifier "城市""#);
    assert_eq!(reference, r#"SourceRef "=猫"@11..15"#);
    assert_eq!(operation, format!("Binary {left} <= {right}"));
    assert_eq!(text.lines().next().unwrap(), format!("root {root}"));
}

#[test]
fn syntax_preserves_grouping_and_the_name_before_normalization() {
    let source = "é where { e\u{301} = (001) }";
    let text = inspect("ast", source);
    let ast = rows(&text);
    let (number, digits) = ast["18..21"];
    let (group, inner) = ast["17..22"];
    let (body, name) = ast["0..2"];
    assert_eq!(digits, r#"Number "001""#);
    assert_eq!(name, r#"Identifier "é""#);
    assert_eq!(inner, format!("Group {number}"));
    assert_eq!(
        ast["0..24"].1,
        format!(r#"Where {body} {{"e\u{{301}}"@11..14 = {group}}}"#)
    );

    let text = inspect("bound", source);
    let bound = rows(&text);
    let (binding, definition) = bound["11..14"];
    assert_eq!(
        definition,
        format!("Definition \"é\" = {}", bound["18..21"].0)
    );
    assert_eq!(bound["0..2"].1, format!("Reference {binding}"));
}

#[test]
fn bound_references_distinguish_a_parameter_from_a_shadowed_definition() {
    let text = inspect("bound", "[x, (|x| x)] where { x = 1 }");
    let bound = rows(&text);
    let (outer, definition) = bound["21..22"];
    let (inner, parameter) = bound["6..7"];
    let (body, reference) = bound["9..10"];
    assert_eq!(
        definition,
        format!("Definition \"x\" = {}", bound["25..26"].0)
    );
    assert_eq!(parameter, "Parameter \"x\"");
    assert_eq!(bound["1..2"].1, format!("Reference {outer}"));
    assert_eq!(reference, format!("Reference {inner}"));
    assert_eq!(bound["5..10"].1, format!("Lambda [{inner}] -> {body}"));
    assert_eq!(
        bound["0..28"].1,
        format!("Where {} [{outer}]", bound["0..12"].0)
    );
    assert_eq!(
        text.lines().next().unwrap(),
        format!("root {}", bound["0..28"].0)
    );
}

#[test]
fn literals_and_unresolved_references_stay_on_one_line() {
    let source = "[000, <\r\n猫>, <>, \"猫\\n\", \"\x1b[31m\"]";
    for (stage, number, reference) in [
        ("ast", "Number", "SourceRef"),
        ("bound", "Integer", "SourceRef"),
        ("computation", "return Integer", "load"),
    ] {
        let text = inspect(stage, source);
        assert!(!text.contains(['\r', '\x1b']));
        let table = rows(&text);
        assert_eq!(table.len(), 6);
        assert_eq!(table["1..4"].1, format!(r#"{number} "000""#));
        assert_eq!(table["6..13"].1, format!(r#"{reference} "\r\n猫"@7..12"#));
        assert_eq!(table["15..17"].1, format!(r#"{reference} ""@16..16"#));
        assert!(table["28..35"].1.ends_with(r#"String "\u{1b}[31m""#));
        if stage == "ast" {
            assert_eq!(table["19..26"].1, r#"String "猫\n" from "\"猫\\n\"""#);
        } else {
            assert!(table["19..26"].1.ends_with(r#"String "猫\n""#));
        }
        let items = ["1..4", "6..13", "15..17", "19..26", "28..35"].map(|range| table[range].0);
        let expected = if stage == "computation" {
            let items = items.map(|id| format!("delay {id} []"));
            format!("return List [{}]", items.join(", "))
        } else {
            format!("List [{}]", items.join(", "))
        };
        assert_eq!(table["0..36"].1, expected);
    }
}

#[test]
fn computation_separates_entry_and_delay_origins_from_their_operations() {
    let text = inspect(
        "computation",
        "if true then [if true then 007 else null] else <./missing>",
    );
    let code = rows(&text);
    let (root, list) = code["13..41"];
    let (element, value) = code["27..30"];
    assert_eq!(
        text.lines().next().unwrap(),
        format!("root {root} origin 0..58")
    );
    assert_eq!(
        list,
        format!("return List [delay {element} origin 14..40 []]")
    );
    assert_eq!(value, "return Integer \"007\"");
    assert_eq!(code.len(), 2);
}

#[test]
fn nested_operations_show_their_own_continuations_and_captures() {
    let text = inspect(
        "computation",
        "|p, f, x| (if p then f else null)(x, arcanum x, x + 1)",
    );
    let code = rows(&text);
    let (call, apply) = code["10..54"];
    let (callee, branch) = code["11..32"];
    let (condition, test) = code["14..15"];
    let (yes, function) = code["21..22"];
    let (no, _) = code["28..32"];
    let (delayed, value) = code["37..46"];
    let (sum, add) = code["48..53"];
    let (left, operand) = code["48..49"];
    let (right, _) = code["52..53"];
    let p = test.strip_prefix("force ").unwrap();
    let f = function.strip_prefix("force ").unwrap();
    let x = operand.strip_prefix("force ").unwrap();
    assert_eq!(HashSet::from([p, f, x]).len(), 3);
    assert_eq!(
        code["0..54"].1,
        format!("return Function [{p}, {f}, {x}] -> {call} []")
    );
    assert_eq!(
        apply,
        format!(
            "eval {callee} save [{x}] then Apply [reuse {x}, delay {delayed} [{x}], delay {sum} [{x}]]"
        )
    );
    assert_eq!(
        branch,
        format!("eval {condition} save [{f}] then Branch {yes} else {no}")
    );
    assert_eq!(value, format!("return Arcanum reuse {x}"));
    assert_eq!(
        add,
        format!("eval {left} save [] then Arithmetic + {right}")
    );
}

#[test]
fn continuations_distinguish_short_circuit_and_comparison_operators() {
    let text = inspect("computation", "|x,y| x != y or x == y and y >= x");
    let code = rows(&text);
    for (range, op) in [
        ("6..33", "ShortCircuit or"),
        ("6..12", "Compare !="),
        ("16..33", "ShortCircuit and"),
        ("16..22", "Compare =="),
        ("27..33", "Compare >="),
    ] {
        assert!(code[range].1.contains(&format!(" then {op} ")), "{text}");
    }
}

#[test]
fn recursive_definitions_and_closures_refer_back_to_the_same_local() {
    let text = inspect("computation", "f where { x = x, f = || x }");
    let code = rows(&text);
    let (body, demand) = code["0..1"];
    let (value, recursive) = code["14..15"];
    let (closure, function) = code["21..25"];
    let (read, captured) = code["24..25"];
    let f = demand.strip_prefix("force ").unwrap();
    let x = recursive.strip_prefix("force ").unwrap();
    assert_ne!(x, f);
    assert_eq!(captured, recursive);
    assert_eq!(function, format!("return Function [] -> {read} [{x}]"));
    assert_eq!(
        code["0..27"].1,
        format!("letrec {{{x} = {value} [{x}], {f} = {closure} [{x}]}} in {body} [{f}]")
    );
}

#[test]
fn only_wide_capture_plans_are_summarized() {
    for width in [32, 33] {
        let names = (0..width)
            .map(|i| format!("x{i}"))
            .collect::<Vec<_>>()
            .join(",");
        // The closure, pending call and delayed list all capture the parameters.
        let source = format!("|{names}| || x0([{names}])");
        let compact = inspect("computation", &source);
        let mut cli = support::cli(&["inspect", "computation", "--full", "-"]);
        let (full, err) = support::checked(&mut cli, source.as_bytes(), 0);
        assert!(err.is_empty());
        for (text, summarized) in [(&compact, width > 32), (&full, false)] {
            let code = rows(text);
            let function = code[format!("0..{}", source.len()).as_str()].1;
            let (params, _) = function
                .strip_prefix("return Function [")
                .unwrap()
                .split_once("] -> ")
                .unwrap();
            let params: Vec<_> = params.split(", ").collect();
            assert_eq!(params.len(), width);
            let operands = params
                .iter()
                .map(|id| format!("reuse {id}"))
                .collect::<Vec<_>>()
                .join(", ");
            assert!(text.contains(&format!("return List [{operands}]")));

            let (_, saved) = text.split_once(" save [").unwrap();
            let (plan, _) = saved.split_once("] then Apply [").unwrap();
            if summarized {
                assert_eq!(plan, "33 locals");
                assert_eq!(text.matches("[33 locals]").count(), 3);
            } else {
                assert!(!text.contains(" locals]"));
                let expected: HashSet<_> = params.into_iter().collect();
                assert_eq!(expected.len(), width);
                assert_eq!(plan.split(", ").count(), width);
                assert_eq!(plan.split(", ").collect::<HashSet<_>>(), expected);
            }
        }
    }
}

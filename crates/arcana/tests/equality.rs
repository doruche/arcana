use arcana::{ErrorKind, View, evaluate};

fn compare(source: &str) -> Result<bool, ErrorKind> {
    let mut eval = evaluate(source).unwrap();
    match eval.observe(eval.root()) {
        Ok(View::Boolean(answer)) => Ok(answer),
        Ok(other) => panic!("{source}: expected a Boolean, got {other:?}"),
        Err(error) => Err(error.kind()),
    }
}

#[test]
fn back_edges_revisit_containers_through_any_alias_including_the_initial_pair() {
    // Skipping the back edge must leave the inner pair's second member
    // ahead of the outer pair's second member.
    for expression in [
        "x == y",
        "[x] == [y]",
        "[if true then x else x] == [if true then y else y]",
    ] {
        for (definitions, expected) in [
            (
                "x = [[x,true],decipher null], y = [[y,false],decipher null]",
                Ok(false),
            ),
            ("x = [[x,0],1/0], y = [[y,true],1/0]", Ok(false)),
            (
                "x = [s,1], y = [t,2], s = [x,f], t = [y,f], f = || null",
                Err(ErrorKind::FunctionComparison),
            ),
            (
                "x = {a: {a:x,b:1}, b:1/0}, y = {a: {a:y,b:2}, b:1/0}",
                Ok(false),
            ),
        ] {
            let source = format!("{expression} where {{ {definitions} }}");
            assert_eq!(compare(&source), expected, "{source}");
        }
    }
}

#[test]
fn equality_checks_the_shape_before_members_and_stops_at_a_difference() {
    for (source, expected) in [
        ("[1, true] == [1, true]", true),
        ("[1, true] != [1, true]", false),
        ("{ x: 1 } == { x: 2 }", false),
        ("[1 / 0] == []", false),
        ("{ a: 1 / 0, b: 2 } != { a: 1, c: 2 }", true),
        ("[[1, || 0], 1 / 0] == [[2, || 0], false]", false),
        ("{ z: || 0, a: 1 } == { z: || 0, a: 2 }", false),
        ("{ z: || 0, a: 1 } == { a: 2, z: || 0 }", false),
        ("{ é: 0, b: null } == { b: null, e\u{301}: -0 }", true),
        (r#""é" == "e\u{301}""#, false),
        ("[a,a] == [a,a] where { a = arcanum (1 / 0) }", true),
        ("{ x: arcanum null } != { x: arcanum null }", true),
        ("[[1] == [1], 2] == [true, 2]", true),
    ] {
        assert_eq!(compare(source), Ok(expected), "{source}");
    }
}

#[test]
fn different_kinds_are_unequal_in_either_order_without_opening_the_values() {
    let values = [
        "null",
        "true",
        "1",
        r#""1""#,
        "{ a: 1 / 0 }",
        "[1 / 0]",
        "(|| 1 / 0)",
        "arcanum (1 / 0)",
    ];
    for left in values {
        for right in values {
            if left == right {
                continue;
            }
            for (op, expected) in [("==", false), ("!=", true)] {
                let source = format!("{left} {op} {right}");
                assert_eq!(compare(&source), Ok(expected), "{source}");
            }
        }
    }
}

#[test]
fn a_kind_difference_stops_the_whole_comparison_at_the_first_differing_member() {
    for (source, expected) in [
        (r#"["family", 0] == ["family", "first"]"#, false),
        ("{a: [null]} != {a: [0]}", true),
        ("[1, 1 / 0] == [true, 1 / 0]", false),
        ("{ z: || 1, a: [] } != { z: || 2, a: {} }", true),
        ("[f, f] != [null, f] where { f = || 0 }", true),
        ("[1 == true, 2] == [false, 2]", true),
    ] {
        assert_eq!(compare(source), Ok(expected), "{source}");
    }
}

#[test]
fn reaching_two_functions_fails_even_behind_shared_handles() {
    for source in [
        "(|| 0) != (|| 1)",
        "f == f where { f = |x| x }",
        "[f] == [f] where { f = |x| x }",
        "[f, 1] != [f, null] where { f = || 0 }",
        "x != x where { x = { f: || null } }",
        "r == r where { r = [r, || 0] }",
        "{ z: 1, a: || 1 } == { z: 2, a: || 1 }",
    ] {
        assert_eq!(
            compare(source),
            Err(ErrorKind::FunctionComparison),
            "{source}"
        );
    }
}

#[test]
fn finite_cycles_compare_by_unfolding_pairs() {
    for (source, expected) in [
        ("x == y where { x = [x], y = [[y]] }", true),
        ("x == y where { x = [x, 1], y = [[y, 2], 1] }", false),
        ("x == y where { x = { next: x }, y = { next: y } }", true),
        (
            "x == y where { x = [x, a], y = [y, a], a = arcanum x }",
            true,
        ),
        (
            "x == y where { x = [x, arcanum x], y = [y, arcanum y] }",
            false,
        ),
    ] {
        assert_eq!(compare(source), Ok(expected), "{source}");
    }
    // A recursive computation of equality has not produced the element yet.
    assert_eq!(
        compare("x == x where { x = [x == x] }"),
        Err(ErrorKind::CyclicDemand)
    );
}

#[test]
fn comparison_notes_follow_normalized_names_and_leave_finished_members() {
    for (source, path) in [
        ("{ a: [1, || 0] } == { a: [1, || 1] }", ".a[1]"),
        (
            "x != x where { x = { e\u{301}: [true, || 0], a: [{ back: x }] } }",
            ".é[1]",
        ),
        (
            "x == y where { x = [[x, || 0], 1/0], y = [[y, || 1], 1/0] }",
            "[0][1]",
        ),
    ] {
        let mut eval = evaluate(source).unwrap();
        let error = eval.observe(eval.root()).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::FunctionComparison, "{source}");
        assert_eq!(error.context().count(), 1);
        let frame = error.context().next().unwrap();
        assert_eq!(frame.note().message, format!("while comparing {path}"));
        assert!(frame.path().is_none());
        assert_eq!(frame.note().range, error.diagnostics()[0].range);
    }
}

#[test]
fn nested_comparisons_annotate_their_own_demand_without_changing_a_shared_failure() {
    let mut eval = evaluate(
        "[[true] == [{a: 0} == {a: bad}], {b: bad} == {b: null}, bad] where { bad = 1 / 0 }",
    )
    .unwrap();
    let View::List(items) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    for (i, expected) in [
        (0, vec!["while comparing [0]", "while comparing .a"]),
        (1, vec!["while comparing .b"]),
        (2, vec![]),
    ] {
        let error = eval.observe(items.get(i).unwrap()).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::DivisionByZero);
        let notes: Vec<_> = error
            .context()
            .map(|frame| frame.note().message.as_str())
            .collect();
        assert_eq!(notes, expected, "{error}");
    }
}

//! Test the runtime independently of the installed libraries. An embedder
//! can bind the native namespace without a manifest or an implicit global.

use std::fs;
use std::path::Path;

use arcana::{ErrorKind, Evaluation, View, evaluate_with, load_with};
use arcana_resolver::{Dependencies, Dependency, Error};
use tempfile::tempdir;

struct Builtins;

impl Dependencies for Builtins {
    fn dependency(&mut self, _: &Path, name: &str) -> Result<Dependency, Error> {
        match name {
            "rt" => Ok(Dependency::Native),
            _ => Err(Error::Dependency(format!("unknown dependency '{name}'"))),
        }
    }
}

fn entry(source: &str) -> Evaluation {
    evaluate_with(source, ".", Builtins).unwrap()
}

fn check(source: &str) {
    let mut eval = entry(source);
    let result = eval.observe(eval.root());
    assert!(
        matches!(result, Ok(View::Boolean(true))),
        "{source}: {result:?}"
    );
}

#[test]
fn views_agree_with_native_type_names_and_diagnostic_labels() {
    for (expression, label) in [
        ("null", "null"),
        ("true", "Boolean"),
        ("1", "number"),
        (r#""x""#, "string"),
        ("{ a: 1/0 }", "record"),
        ("[1/0]", "list"),
        ("|| 1/0", "function"),
        ("<rt/type>", "function"),
        ("arcanum (1/0)", "Arcanum"),
    ] {
        let invalid = if label == "number" { "not x" } else { "-x" };
        let mut eval = entry(&format!(
            "[x, <rt/type>(x), {invalid}] where {{ x = {expression} }}"
        ));
        let View::List(items) = eval.observe(eval.root()).unwrap() else {
            panic!("{expression}")
        };
        let mut read = |i| eval.observe(items.get(i).unwrap());
        let view = read(0).unwrap();
        assert_eq!(view.kind(), label);
        assert_eq!(view.type_name(), label.to_ascii_lowercase());
        assert!(matches!(read(1), Ok(View::String(s)) if &*s == view.type_name()));
        let error = read(2).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::TypeMismatch);
        assert!(error.diagnostics()[0].message.ends_with(label), "{error}");
    }
}

#[test]
fn native_functions_have_the_same_public_kind_and_call_rules_as_closures() {
    let mut eval = entry(
        r#"[
        <rt/type>,
        <rt/type>(<rt/type>),
        (|f| f)(<rt/type>)(arcanum (1 / 0)),
        <rt/list/generate>(2, <rt/type>),
        <rt/type>(1 / 0, 2),
        <rt/type> == (|| null),
        <rt/type> != <rt/type>,
        <rt/type>(),
        <rt/missing>,
        <native/type>,
    ]"#,
    );
    let View::List(items) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    let mut read = |i| eval.observe(items.get(i).unwrap());
    assert!(matches!(read(0), Ok(View::Function)));
    assert!(matches!(read(1), Ok(View::String(s)) if &*s == "function"));
    assert!(matches!(read(2), Ok(View::String(s)) if &*s == "arcanum"));
    let View::List(generated) = read(3).unwrap() else {
        panic!()
    };
    for (i, kind) in [
        (4, ErrorKind::ArityMismatch),
        (5, ErrorKind::FunctionComparison),
        (6, ErrorKind::FunctionComparison),
        (7, ErrorKind::ArityMismatch),
        (8, ErrorKind::InvalidReference),
        (9, ErrorKind::Dependency),
    ] {
        assert_eq!(read(i).unwrap_err().kind(), kind);
    }
    assert!(matches!(
        eval.observe(generated.get(1).unwrap()),
        Ok(View::String(s)) if &*s == "number"
    ));
}

#[test]
fn native_arity_is_checked_before_allocating_or_demanding_arguments() {
    for (function, expected) in [
        ("type", 1),
        ("error", 1),
        ("list/length", 1),
        ("list/generate", 2),
        ("list/concat", 1),
        ("record/entries", 1),
        ("record/from_entries", 1),
        ("record/get", 2),
        ("record/has", 2),
        ("string/concat", 1),
        ("string/to_code_points", 1),
        ("string/from_code_points", 1),
    ] {
        for count in [expected - 1, expected + 1] {
            let args = vec!["1 / 0"; count].join(", ");
            let source = format!("<rt/{function}>({args})");
            let mut eval = entry(&source);
            let before = eval.statistics();
            let error = eval.observe(eval.root()).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::ArityMismatch, "{source}");
            assert_eq!(eval.statistics().cells_allocated, before.cells_allocated);
        }
    }
}

#[test]
fn native_operations_check_inputs_in_demand_order() {
    use ErrorKind::*;
    for (source, kind) in [
        ("<rt/type>(1 / 0)", DivisionByZero),
        ("<rt/error>(1)", TypeMismatch),
        ("<rt/list/length>({})", TypeMismatch),
        ("<rt/list/generate>(false, 1 / 0)", TypeMismatch),
        ("<rt/list/generate>(-1, 1 / 0)", InvalidArgument),
        ("<rt/list/generate>(1 / 2, 1 / 0)", InvalidArgument),
        (
            "<rt/list/generate>(18446744073709551616, 1 / 0)",
            InvalidArgument,
        ),
        ("<rt/list/generate>(1, null)[0]", TypeMismatch),
        ("<rt/list/generate>(1, || null)[0]", ArityMismatch),
        ("<rt/list/generate>(1, <rt/record/get>)[0]", ArityMismatch),
        ("<rt/list/generate>(0, 1 / 0)[0]", IndexOutOfBounds),
        ("<rt/list/concat>([[], 1, 1 / 0])", TypeMismatch),
        ("<rt/list/concat>([[1 / 0], {}.missing])", MissingField),
        ("<rt/record/entries>([])", TypeMismatch),
        ("<rt/record/has>([], 1 / 0)", TypeMismatch),
        ("<rt/record/has>({}, null)", TypeMismatch),
        ("<rt/record/get>({}, \"missing\")", MissingField),
        ("<rt/record/from_entries>([1, 1 / 0])", TypeMismatch),
        ("<rt/record/from_entries>([{value: 1 / 0}])", MissingField),
        ("<rt/record/from_entries>([{name: 1 / 0}])", MissingField),
        (
            "<rt/record/from_entries>([{name: 0, value: null}])",
            TypeMismatch,
        ),
        (
            "<rt/record/from_entries>([{name: 1 / 0, value: null}])",
            DivisionByZero,
        ),
        ("<rt/string/concat>([true, 1 / 0])", TypeMismatch),
        ("<rt/string/to_code_points>([0])", TypeMismatch),
        ("<rt/string/from_code_points>([false])", TypeMismatch),
    ] {
        let mut eval = entry(source);
        let error = eval.observe(eval.root()).unwrap_err();
        assert_eq!(error.kind(), kind, "{source}: {error}");
    }
}

#[test]
fn invalid_scan_members_identify_the_first_bad_position() {
    for source in [
        "<rt/list/concat>([[], false, 1 / 0])",
        r#"<rt/string/concat>(["ok", false, 1 / 0])"#,
        "<rt/string/from_code_points>([42, false, 1 / 0])",
        r#"<rt/record/from_entries>([{name: "x", value: 0}, false, 1 / 0])"#,
        r#"<rt/record/from_entries>([{name: "x", value: 0}, {name: false, value: 1 / 0}])"#,
    ] {
        let mut eval = entry(source);
        let error = eval.observe(eval.root()).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::TypeMismatch, "{source}: {error}");
        assert!(
            error.diagnostics()[0].message.contains("index 1"),
            "{error}"
        );
    }
}

#[test]
fn reporting_an_error_retains_the_call_site_and_allows_other_observations() {
    let temp = tempdir().unwrap();
    let path = temp.path().join("main.arc");
    fs::write(temp.path().join("lib.arc"), "|fail| fail(\"bad model\")").unwrap();
    fs::write(&path, "[<./lib.arc>(<rt/error>), true]").unwrap();
    let mut eval = load_with(path, Builtins).unwrap();
    let View::List(items) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    for _ in 0..2 {
        let error = eval.observe(items.get(0).unwrap()).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::ExplicitError);
        assert_eq!(error.diagnostics()[0].message, "bad model");
        assert!(error.path().unwrap().ends_with("lib.arc"));
        assert_eq!(
            error
                .source_text()
                .unwrap()
                .slice(error.diagnostics()[0].range.clone()),
            Some("fail(\"bad model\")")
        );
        let caller = error.context().next().unwrap();
        assert!(caller.path().unwrap().ends_with("main.arc"));
        assert_eq!(caller.note().message, "function called here");
        assert!(matches!(
            eval.observe(items.get(1).unwrap()),
            Ok(View::Boolean(true))
        ));
    }
}

#[test]
fn generated_cells_have_origins_independent_updates_and_stable_aliases() {
    let mut eval = entry(
        "[xs, <rt/list/concat>([xs, xs])] where {
            xs = if true then <rt/list/generate>(3, f) else null,
            f = |i| if i == 0 then xs[0] else arcanum i,
        }",
    );
    let View::List(root) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    // The suspension originates at the conditional. Generated elements
    // and their index arguments originate at the operation it selects.
    let source = eval.origin(root.get(0).unwrap()).unwrap();
    assert_eq!(
        source.source_text().slice(source.range()),
        Some("if true then <rt/list/generate>(3, f) else null")
    );
    let [xs, joined] = [0, 1].map(|i| {
        let View::List(list) = eval.observe(root.get(i).unwrap()).unwrap() else {
            panic!()
        };
        list
    });
    assert_ne!(xs.id(), joined.id());
    let origin = eval.origin(joined.get(3).unwrap()).unwrap();
    assert_eq!(
        origin.source_text().slice(origin.range()),
        Some("<rt/list/generate>(3, f)")
    );
    for bad in [xs.get(0), joined.get(3)] {
        let failure = eval.observe(bad.unwrap()).unwrap_err();
        assert_eq!(failure.kind(), ErrorKind::CyclicDemand);
        assert_eq!(failure.diagnostics()[0].range, origin.range());
    }
    let [first, second, again] = [1, 2, 4].map(|i| {
        let View::Arcanum(token) = eval.observe(joined.get(i).unwrap()).unwrap() else {
            panic!()
        };
        assert_eq!(
            eval.origin(token.payload()).unwrap().range(),
            origin.range()
        );
        token.identity()
    });
    assert_eq!(first, again);
    assert_ne!(first, second);
    let mut other = entry("42");
    for handle in xs.iter() {
        assert_eq!(
            other.origin(handle).unwrap_err().kind(),
            ErrorKind::ForeignHandle
        );
        assert_eq!(
            other.observe(handle).unwrap_err().kind(),
            ErrorKind::ForeignHandle
        );
    }
}

#[test]
fn huge_shapes_need_only_the_selected_elements_including_during_equality() {
    let source = format!(
        "[xs, xs != ys, <rt/list/concat>([xs, [0]])] where {{
            xs = <rt/list/generate>({}, |i| i),
            ys = <rt/list/generate>({}, |i| if i == 0 then -1 else 1 / 0),
        }}",
        usize::MAX,
        usize::MAX,
    );
    let mut eval = entry(&source);
    let View::List(root) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    let View::List(xs) = eval.observe(root.get(0).unwrap()).unwrap() else {
        panic!()
    };
    assert_eq!(xs.len(), usize::MAX);
    assert_eq!(xs.iter().len(), usize::MAX);
    assert!(xs.get(usize::MAX).is_none());
    let View::Number(last) = eval.observe(xs.iter().next_back().unwrap()).unwrap() else {
        panic!()
    };
    assert_eq!(last.as_u64(), Some((usize::MAX - 1) as u64));
    let mut steps = 200;
    assert!(matches!(
        eval.observe_with_budget(root.get(1).unwrap(), &mut steps),
        Ok(Some(View::Boolean(true)))
    ));
    assert_eq!(
        eval.observe(root.get(2).unwrap()).unwrap_err().kind(),
        ErrorKind::InvalidArgument
    );
}

#[test]
fn comparing_a_generated_list_with_itself_still_reaches_the_last_failure() {
    let mut eval = entry(
        "xs == xs where {
            xs = <rt/list/generate>(256, |i| if i == 255 then 1 / 0 else i),
        }",
    );
    let error = eval.observe(eval.root()).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::DivisionByZero);
    assert_eq!(
        error.context().next().unwrap().note().message,
        "while comparing [255]"
    );
}

#[test]
fn generated_cycles_can_be_productive_and_compared_by_unfolding() {
    check(
        "x == y where {
        x = <rt/list/generate>(2, |i| if i == 0 then x else 1),
        y = [y, 1],
    }",
    );
    check(
        "x != y where {
        x = <rt/list/generate>(2, |i| if i == 0 then x else 1),
        y = [y, 2],
    }",
    );
}

#[test]
fn record_round_trips_use_identifier_rules_and_do_not_rebuild_values() {
    check(
        r#"r.é == <rt/record/get>(s, "e\u{301}")
        and <rt/record/has>(s, "é") and <rt/record/entries>(s)[0].name == "é"
        where {
            r = { é: arcanum (1 / 0), bad: 1 / 0 },
            s = <rt/record/from_entries>(<rt/record/entries>(r)),
        }"#,
    );
    for name in ["", "true", "where", "arcanum", "a b", "1st", "x-y"] {
        let mut eval = entry(&format!(
            r#"<rt/record/from_entries>([{{name: "{name}", value: 1 / 0}}])"#
        ));
        let error = eval.observe(eval.root()).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidArgument);
        assert!(
            error.diagnostics()[0]
                .message
                .contains("invalid field name")
        );
    }
    let mut eval = entry(
        r#"<rt/record/from_entries>([
        { name: "é", value: 1 / 0 }, { name: "e\u{301}", value: 1 / 0 }, 1 / 0
    ])"#,
    );
    let error = eval.observe(eval.root()).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::InvalidArgument);
    assert!(
        error.diagnostics()[0]
            .message
            .contains("duplicate field 'é'")
    );
}

#[test]
fn projected_elements_share_their_construction_and_keep_field_origins() {
    let mut eval = entry(
        r#"[entries, <rt/list/concat>([entries, entries]), <rt/string/to_code_points>("猫🌍")]
        where { entries = <rt/record/entries>({ token: arcanum null, bad: 1 / 0 }) }"#,
    );
    let View::List(root) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    let [entries, aliases, points] = [0, 1, 2].map(|i| {
        let View::List(list) = eval.observe(root.get(i).unwrap()).unwrap() else {
            panic!()
        };
        list
    });
    let last = points.get(1).unwrap();
    let origin = eval.origin(last).unwrap();
    assert_eq!(
        origin.source_text().slice(origin.range()),
        Some(r#"<rt/string/to_code_points>("猫🌍")"#)
    );
    assert!(matches!(eval.observe(last), Ok(View::Number(n)) if n.as_u64() == Some(127757)));
    let [bad, same, token] = [aliases.get(3), entries.get(1), entries.get(0)].map(|handle| {
        let View::Record(entry) = eval.observe(handle.unwrap()).unwrap() else {
            panic!()
        };
        entry
    });
    assert_eq!(bad.id(), same.id());
    assert_ne!(bad.id(), token.id());
    let value = bad.get("value").unwrap();
    let origin = eval.origin(value).unwrap();
    assert_eq!(origin.source_text().slice(origin.range()), Some("1 / 0"));
    assert_eq!(
        eval.observe(value).unwrap_err().kind(),
        ErrorKind::DivisionByZero
    );
    assert!(matches!(
        eval.observe(same.get("name").unwrap()),
        Ok(View::String(s)) if &*s == "bad"
    ));
}

#[test]
fn code_points_are_unicode_scalars_without_replacement_or_normalization() {
    check(
        r#"<rt/string/to_code_points>("\0e\u{301}猫🦀\u{10ffff}") == [0, 101, 769, 29483, 129408, 1114111]"#,
    );
    check(
        r#"<rt/string/from_code_points>([0, 101, 769, 29483, 129408, 1114111]) == "\0e\u{301}猫🦀\u{10ffff}""#,
    );
    for point in [
        "-1",
        "1 / 2",
        "55296",
        "57343",
        "1114112",
        "4294967297",
        "18446744073709551616",
    ] {
        let mut eval = entry(&format!(
            "<rt/string/from_code_points>([0, {point}, 1 / 0])"
        ));
        let error = eval.observe(eval.root()).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidArgument);
        assert!(error.diagnostics()[0].message.contains("index 1"));
    }
}

#[test]
fn interruptions_during_native_scans_and_generated_calls_allow_retry() {
    let source = r#"{ value: r.x, original: token } where {
        token = arcanum null,
        name = <rt/string/concat>(["", <rt/string/from_code_points>([120])]),
        xs = <rt/list/generate>(1, |i| { name: name, value: token }),
        r = <rt/record/from_entries>(<rt/list/concat>([[], xs])),
    }"#;
    for limit in 0..500 {
        let mut eval = entry(source);
        let View::Record(root) = eval.observe(eval.root()).unwrap() else {
            panic!()
        };
        let value = root.get("value").unwrap();
        let mut steps = limit;
        let attempt = eval.observe_with_budget(value, &mut steps).unwrap();
        let View::Arcanum(original) = eval.observe(root.get("original").unwrap()).unwrap() else {
            panic!()
        };
        let View::Arcanum(after) = eval.observe(value).unwrap() else {
            panic!()
        };
        assert_eq!(original.identity(), after.identity());
        if let Some(View::Arcanum(first)) = attempt {
            assert_eq!(first.identity(), after.identity());
            return;
        }
        assert_eq!(steps, 0);
    }
    panic!("the finite scan never completed");
}

#[test]
fn nested_generation_and_joined_views_use_bounded_host_stack() {
    check(
        "xs[10000] == 10000 where {
        xs = <rt/list/generate>(10001, |i| if i == 0 then 0 else 1 + xs[i - 1]),
    }",
    );
    let mut eval = entry(
        "build(10000) where {
            build = |n| if n == 0 then [] else <rt/list/concat>([build(n - 1), [n]]),
        }",
    );
    let View::List(xs) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    assert_eq!(xs.len(), 10000);
    assert!(
        matches!(eval.observe(xs.get(0).unwrap()), Ok(View::Number(n)) if n.as_i64() == Some(1))
    );
    drop(eval);
    drop(xs);
}

#[test]
fn joining_uneven_subtrees_preserves_both_orders_and_the_original_views() {
    // Interleave singletons with wide generated leaves, retaining every
    // intermediate list. Exercise both spines and both rotation directions.
    let mut eval = entry(
        "built where {
            built = <rt/list/generate>(251, |n| if n == 0 then [] else <rt/list/concat>([
                if n % 3 == 1 then piece(n) else [],
                built[n - 1],
                if n % 3 == 1 then [] else piece(n),
            ])),
            piece = |n| <rt/list/concat>(<rt/list/generate>(n % 7 + 1, |i|
                if i % 2 == 0 then [n] else <rt/list/generate>(2, |j| -n)
            )),
        }",
    );
    let View::List(root) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    for n in [250, 6, 3, 1] {
        let mut expected = Vec::new();
        for k in 1..=n {
            let mut piece = Vec::new();
            for j in 0..=k % 7 {
                if j % 2 == 0 {
                    piece.push(k);
                } else {
                    piece.extend([-k, -k]);
                }
            }
            if k % 3 == 1 {
                piece.append(&mut expected);
                expected = piece;
            } else {
                expected.append(&mut piece);
            }
        }
        let View::List(list) = eval.observe(root.get(n as usize).unwrap()).unwrap() else {
            panic!()
        };
        assert_eq!(list.len(), expected.len());
        for (handle, want) in list.iter().rev().zip(expected.iter().rev()) {
            let View::Number(got) = eval.observe(handle).unwrap() else {
                panic!()
            };
            assert_eq!(got.as_i64(), Some(*want));
        }
    }
}

#[test]
fn doubling_a_shared_piece_preserves_handles_up_to_the_platform_limit() {
    let bits = usize::BITS;
    let source = format!(
        "[all, all[0] == all[{}], double({bits})] where {{
            piece = [arcanum (1 / 0)],
            double = |n| if n == 0 then piece else (
                <rt/list/concat>([prev, prev]) where {{ prev = double(n - 1) }}
            ),
            all = <rt/list/concat>(<rt/list/generate>({bits}, double)),
        }}",
        usize::MAX - 1,
    );
    let mut eval = entry(&source);
    let View::List(root) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    let View::List(xs) = eval.observe(root.get(0).unwrap()).unwrap() else {
        panic!()
    };
    assert_eq!(xs.len(), usize::MAX);
    assert!(matches!(
        eval.observe(root.get(1).unwrap()),
        Ok(View::Boolean(true))
    ));
    let error = eval.observe(root.get(2).unwrap()).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::InvalidArgument);
}

//! Exercise the installed public API where a Boolean Arcana case cannot
//! distinguish the error, its origin or which observations remain possible.

use arcana::{ErrorKind, Evaluation, View, load_with};
use arcana_project::Projects;

use super::Files;

fn model(files: &Files, expression: &str) -> Evaluation {
    files.write(
        "main.arc",
        format!("{expression} where {{ core = <core/main.arc>, std = <std/main.arc> }}"),
    );
    load_with(files.path("main.arc"), Projects::default()).unwrap()
}

fn failure(expression: &str, kind: ErrorKind, message: &str) {
    let files = Files::new();
    let mut eval = model(&files, expression);
    let error = eval.observe(eval.root()).unwrap_err();
    assert_eq!(error.kind(), kind, "{expression}: {error}");
    assert!(
        error.diagnostics()[0].message.contains(message),
        "{expression}: {error}"
    );
}

#[test]
fn explicit_errors_preserve_the_message_and_identify_the_caller() {
    let files = Files::new();
    let mut eval = model(
        &files,
        r#"{
            direct: core.error("line\n二\r\t\u{1b}"),
            invalid: core.require(false, "bad age", 1 / 0),
            valid: core.require(true, bad, 42),
        } where { bad = core.error("unused") }"#,
    );
    let View::Record(record) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    let main = files.path("main.arc").canonicalize().unwrap();
    let mut read = |name| eval.observe(record.get(name).unwrap());
    let error = read("direct").unwrap_err();
    assert_eq!(error.kind(), ErrorKind::ExplicitError);
    assert_eq!(error.path(), Some(main.as_path()));
    assert_eq!(error.diagnostics()[0].message, "line\n二\r\t\x1b");
    for _ in 0..2 {
        let error = read("invalid").unwrap_err();
        assert_eq!(error.kind(), ErrorKind::ExplicitError);
        assert_eq!(error.diagnostics()[0].message, "bad age");
        let caller = error.context().next().unwrap();
        assert_eq!(caller.path(), Some(main.as_path()));
        assert_eq!(
            caller.source_text().slice(caller.note().range.clone()),
            Some(r#"core.require(false, "bad age", 1 / 0)"#)
        );
    }
    assert!(matches!(read("valid"), Ok(View::Number(n)) if n.as_i64() == Some(42)));
}

#[test]
fn library_failures_locate_both_user_calls_and_user_callbacks() {
    let files = Files::new();
    let query = "std.references.collect_to_depth(arcanum {}, -1)";
    let check = r#"<core/main.arc>.require(false, "bad distance", n)"#;
    files.write("leg.arc", format!("|n| {check}"));
    for (source, file, expected) in [
        (format!("if true then {query} else null"), "main.arc", query),
        (
            "core.list.map([1], <./leg.arc>)[0]".into(),
            "leg.arc",
            check,
        ),
    ] {
        let mut eval = model(&files, &source);
        let error = eval.observe(eval.root()).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::ExplicitError);
        assert!(error.path().unwrap().ends_with("core/main.arc"));
        let path = files.path(file).canonicalize().unwrap();
        assert!(
            error.context().any(|context| {
                context.path() == Some(&path)
                    && context.source_text().slice(context.note().range.clone()) == Some(expected)
            }),
            "{error:#}"
        );
    }
}

#[test]
fn a_delayed_model_call_keeps_its_site_separate_from_its_callers() {
    let files = Files::new();
    let mut eval = model(
        &files,
        r#"[read(100), bad, core.list.generate(1, leg)[0], leg()] where {
            read = |n| if n == 0 then bad else read(n - 1),
            bad = leg(0),
            leg = |n| core.require(n > 0, "bad distance", true),
        }"#,
    );
    let View::List(items) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    let main = files.path("main.arc").canonicalize().unwrap();
    let calls = [
        "read(100)",
        "leg(0)",
        r#"core.require(n > 0, "bad distance", true)"#,
    ];
    // The generated element evaluates the body of leg, without running
    // the source call to generate again.
    for i in [0, 1, 0, 2] {
        let error = eval.observe(items.get(i).unwrap()).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::ExplicitError);
        let sites: Vec<_> = error
            .context()
            .map(|frame| {
                assert_eq!(frame.path(), Some(main.as_path()));
                frame
                    .source_text()
                    .slice(frame.note().range.clone())
                    .unwrap()
            })
            .collect();
        assert_eq!(sites, calls[i..]);
    }
    // No extra note when the call already has the primary diagnostic.
    let error = eval.observe(items.get(3).unwrap()).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::ArityMismatch);
    assert_eq!(error.context().count(), 0);
}

#[test]
fn library_preconditions_fail_before_unused_values() {
    for (expression, message) in [
        ("core.list.first([])", "nonempty list"),
        ("core.list.single([1 / 0, 2])", "exactly one element"),
        ("core.list.find([], 1 / 0)", "no match"),
        ("core.list.range(3, 2)", "integer bounds"),
        ("core.list.range(0, 1 / 2)", "integer bounds"),
        ("core.list.slice([1 / 0], 1, 0)", "integer bounds"),
        ("core.list.take([], 1)", "integer bounds"),
        ("core.list.drop([], -1)", "integer bounds"),
        ("core.number.clamp(1 / 0, 2, 1)", "lower <= upper"),
        (r#"core.string.split(1 / 0, "")"#, "nonempty separator"),
    ] {
        failure(expression, ErrorKind::ExplicitError, message);
    }
    failure(
        r#"core.record.pick({a: 1 / 0}, ["é", "e\u{301}"])"#,
        ErrorKind::InvalidArgument,
        "duplicate field 'é'",
    );
    failure(
        r#"core.record.map_entries({x: 1 / 0}, |e| {name: "if", value: e.value})"#,
        ErrorKind::InvalidArgument,
        "invalid field name",
    );
}

#[test]
fn reference_queries_validate_the_depth_before_unfolding() {
    for expression in [
        "std.references.collect_to_depth(arcanum (1 / 0), -1)",
        "std.references.fold_to_depth(arcanum (1 / 0), 1 / 2, null, 1 / 0)",
        "std.references.collect_to_depth(1 / 0, null)",
    ] {
        failure(
            expression,
            ErrorKind::ExplicitError,
            "reference depth must be a nonnegative integer",
        );
    }
    failure(
        "std.references.collect({})",
        ErrorKind::TypeMismatch,
        "expected Arcanum",
    );
    failure(
        "std.references.collect(arcanum [arcanum null, core.error(\"unreadable\")])",
        ErrorKind::ExplicitError,
        "unreadable",
    );
}

#[test]
fn graph_queries_reject_invalid_nodes_when_visited() {
    for expression in [
        "std.graph.reachable({}, |x| [])",
        "std.graph.find_path(arcanum null, |x| [1, 1 / 0], |n| false)",
        "std.graph.has_path(arcanum null, 1 / 0, null)",
        "std.graph.incoming([1], 1 / 0, arcanum null)",
        "std.graph.incoming([arcanum null], |x| [false], arcanum null)",
    ] {
        failure(
            expression,
            ErrorKind::ExplicitError,
            "graph nodes must be Arcanums",
        );
    }
    failure(
        "std.graph.reachable(arcanum null, |x| {})",
        ErrorKind::TypeMismatch,
        "expected list",
    );
}

#[test]
fn a_mapped_callback_retains_its_own_origin_and_the_callers_argument() {
    let files = Files::new();
    files.write("token.arc", "arcanum null");
    files.write("lib/token.arc", "arcanum null");
    files.write(
        "lib/map.arc",
        r#"|x| if x == null then <core/main.arc>.error("missing token")
        else { caller: x, local: <./token.arc>, fresh: arcanum x }"#,
    );
    let mut eval = model(
        &files,
        r#"{
            ok: xs[0].caller == <./token.arc> and xs[0].local == <./lib/token.arc>
                and xs[0].caller != xs[0].local and xs[0].fresh == xs[0].fresh,
            bad: xs[1],
        } where {
            xs = core.list.map([<./token.arc>, null], <./lib/map.arc>),
        }"#,
    );
    let View::Record(fields) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    let bad = fields.get("bad").unwrap();
    let mut steps = 10;
    assert!(eval.observe_with_budget(bad, &mut steps).unwrap().is_none());
    let error = eval.observe(bad).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::ExplicitError);
    assert_eq!(
        error.path().unwrap(),
        files.path("lib/map.arc").canonicalize().unwrap()
    );
    let sites: Vec<_> = error.context().map(|c| c.path().unwrap()).collect();
    assert_eq!(sites[0], files.path("main.arc").canonicalize().unwrap());
    assert!(sites.iter().any(|file| file.ends_with("core/list.arc")));
    assert!(matches!(
        eval.observe(fields.get("ok").unwrap()),
        Ok(View::Boolean(true))
    ));
}

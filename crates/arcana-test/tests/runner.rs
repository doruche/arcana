use std::fs;

use arcana::{ErrorKind, View, evaluate, load_with};
use arcana_project::Projects;
use arcana_test::{Filter, Limit, Mode, Outcome, Report, run};
use tempfile::tempdir;

fn paths(report: &Report) -> Vec<&str> {
    report
        .entries
        .iter()
        .map(|entry| entry.path.as_str())
        .collect()
}

fn inspect(source: &str, mode: Mode, path: Option<&str>) -> Report {
    let filter = path.map(|raw| raw.parse().unwrap());
    run(&mut evaluate(source).unwrap(), mode, filter.as_ref())
}

#[test]
fn only_booleans_decide_and_problems_in_one_path_leave_others_runnable() {
    let report = inspect(
        "{
            bare: true,
            empty: arcanum {},
            payload: arcanum false,
            check: arcanum { check: [true] },
            group: {
                bad: 1 / 0,
                broken: arcanum (decipher 42),
                error: arcanum { check: missing },
                fail: arcanum { check: false },
            },
            pass: arcanum { check: true or (1 / 0), extra: missing },
        } where { missing = {}.absent }",
        Mode::Run,
        None,
    );
    assert!(!report.is_success());
    assert_eq!(
        paths(&report),
        [
            "bare",
            "empty",
            "payload",
            "check",
            "group.bad",
            "group.broken",
            "group.error",
            "group.fail",
            "pass"
        ]
    );
    for entry in &report.entries[..4] {
        assert!(matches!(entry.outcome, Outcome::Invalid(_)));
    }
    for (entry, kind) in report.entries[4..7].iter().zip([
        ErrorKind::DivisionByZero,
        ErrorKind::TypeMismatch,
        ErrorKind::MissingField,
    ]) {
        let Outcome::Error(error) = &entry.outcome else {
            panic!()
        };
        assert_eq!(error.kind(), kind);
    }
    assert!(matches!(report.entries[7].outcome, Outcome::Failed { .. }));
    assert!(matches!(report.entries[8].outcome, Outcome::Passed));
}

#[test]
fn filters_select_normalized_paths_before_opening_siblings() {
    let input = "{
        猫: {
            é: { first: arcanum {check: true}, second: arcanum {check: true} },
            écho: 1 / 0,
        },
        broken: <./absent>,
    }";
    let filter = "猫.e\u{301}";
    for mode in [Mode::List, Mode::Run] {
        let group = inspect(input, mode, Some(filter));
        assert!(group.is_success());
        assert_eq!(paths(&group), ["猫.é.first", "猫.é.second"]);
        let single = inspect(input, mode, Some("猫.é.second"));
        assert!(single.is_success());
        assert_eq!(paths(&single), ["猫.é.second"]);
        for path in ["猫.e", "猫.é.first.check", "unknown"] {
            let missing = inspect(input, mode, Some(path));
            assert!(!missing.is_success());
            assert_eq!(missing.entries.len(), 1);
            assert!(matches!(missing.entries[0].outcome, Outcome::Invalid(_)));
        }
    }
    for invalid in ["a..b", ".x", "x.", "if", "", "a b", "123", "a.b-c"] {
        assert!(invalid.parse::<Filter>().is_err(), "{invalid}");
    }
}

#[test]
fn lists_stop_at_cases_and_do_not_read_checks_or_payloads() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("suite.arc");
    fs::write(
        &file,
        "{
        from_file: arcanum <./payload.arc>,
        from_check: arcanum { check: <./bool.arc> },
        malformed: arcanum 1,
    }",
    )
    .unwrap();
    let mut eval = arcana::load(file).unwrap();
    let list = run(&mut eval, Mode::List, None);
    assert!(list.is_success());
    assert_eq!(paths(&list), ["from_file", "from_check", "malformed"]);
    assert!(
        list.entries
            .iter()
            .all(|entry| matches!(entry.outcome, Outcome::Listed))
    );
    // A previous lookup would have cached the missing file.
    fs::write(dir.path().join("payload.arc"), "{ check: true }").unwrap();
    fs::write(dir.path().join("bool.arc"), "true").unwrap();
    let report = run(&mut eval, Mode::Run, None);
    assert!(matches!(report.entries[0].outcome, Outcome::Passed));
    assert!(matches!(report.entries[1].outcome, Outcome::Passed));
    assert!(matches!(report.entries[2].outcome, Outcome::Invalid(_)));
}

#[test]
fn one_evaluation_shares_the_model_across_files_and_retains_the_call_origin() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("suite.arc");
    let group = dir.path().join("other.arc");
    fs::write(dir.path().join("token.arc"), "arcanum (1 / 0)").unwrap();
    fs::write(&file, "{ other: <./other.arc>(<./token.arc>) }").unwrap();
    fs::write(
        &group,
        "|token| {
        shared: t.equal(token, <./token.arc>),
        different: t.equal(token, arcanum (1 / 0)),
        mixed: t.equal(1, true),
        functions: t.equal(|| 0, || 1),
    } where { t = <test/main.arc> }",
    )
    .unwrap();
    let mut eval = load_with(file, Projects::default()).unwrap();
    let report = run(&mut eval, Mode::Run, None);
    assert!(!report.is_success());
    assert!(matches!(report.entries[0].outcome, Outcome::Passed));
    let entry = &report.entries[1];
    assert_eq!(entry.origin.path().unwrap(), group.canonicalize().unwrap());
    assert_eq!(
        entry.origin.source_text().slice(entry.origin.range()),
        Some("t.equal(token, arcanum (1 / 0))")
    );
    let Outcome::Failed {
        details: Some(details),
        message: None,
    } = entry.outcome
    else {
        panic!()
    };
    let View::Record(values) = eval.observe(details).unwrap() else {
        panic!()
    };
    let [actual, expected] = ["actual", "expected"].map(|name| {
        let View::Arcanum(a) = eval.observe(values.get(name).unwrap()).unwrap() else {
            panic!()
        };
        a.identity()
    });
    assert_ne!(actual, expected);
    assert!(matches!(
        report.entries[2].outcome,
        Outcome::Failed {
            details: Some(_),
            ..
        }
    ));
    let Outcome::Error(error) = &report.entries[3].outcome else {
        panic!()
    };
    assert_eq!(error.kind(), ErrorKind::FunctionComparison);
}

#[test]
fn generated_case_details_preserve_origins_across_files_and_collection() {
    let dir = tempdir().unwrap();
    let generate = "<core/list.arc>.generate(1, make(<./token.arc>))";
    let file = |name: &str| dir.path().join(name).join("main.arc");
    for (name, source) in [
        (
            "entry",
            "<../producer/main.arc>(<../model/main.arc>(<./token.arc>))[0]",
        ),
        ("producer", &format!("|make| {generate}")),
        (
            "model",
            "|a| |b| |i| arcanum {
                check: false,
                details: { entry: a, producer: b, model: <./token.arc>, index: i },
            }",
        ),
    ] {
        fs::create_dir(dir.path().join(name)).unwrap();
        fs::write(file(name), source).unwrap();
    }
    let mut eval = load_with(file("entry"), Projects::default()).unwrap();
    let report = run(&mut eval, Mode::Run, None);
    let Outcome::Failed {
        details: Some(details),
        ..
    } = report.entries[0].outcome
    else {
        panic!("{report:?}")
    };
    drop(report);
    eval.collect_garbage();

    // Only the retained details will demand these three relative references.
    let View::Record(fields) = eval.observe(details).unwrap() else {
        panic!()
    };
    let mut identities = std::collections::HashSet::new();
    for name in ["entry", "producer", "model"] {
        fs::write(dir.path().join(name).join("token.arc"), "arcanum null").unwrap();
        let value = fields.get(name).unwrap();
        let origin = eval.origin(value).unwrap();
        assert_eq!(origin.path().unwrap(), file(name).canonicalize().unwrap());
        assert_eq!(
            origin.source_text().slice(origin.range()),
            Some("<./token.arc>")
        );
        let View::Arcanum(token) = eval.observe(value).unwrap() else {
            panic!()
        };
        assert!(identities.insert(token.identity()));
    }
    let index = fields.get("index").unwrap();
    let origin = eval.origin(index).unwrap();
    assert_eq!(
        origin.path().unwrap(),
        file("producer").canonicalize().unwrap()
    );
    assert_eq!(origin.source_text().slice(origin.range()), Some(generate));
    assert!(matches!(eval.observe(index), Ok(View::Number(n)) if n.as_i64() == Some(0)));
}

#[test]
fn diagnostics_remain_deferred_on_success_and_failure() {
    let dir = tempdir().unwrap();
    let file = dir.path().join("suite.arc");
    fs::write(
        &file,
        "{
        pass: arcanum { check: true, details: <./data>, message: <./text> },
        fail: arcanum { check: false, details: <./data>, message: <./text> },
    }",
    )
    .unwrap();
    let mut eval = arcana::load(file).unwrap();
    let report = run(&mut eval, Mode::Run, None);
    assert!(matches!(report.entries[0].outcome, Outcome::Passed));
    let Outcome::Failed {
        details: Some(details),
        message: Some(message),
    } = report.entries[1].outcome
    else {
        panic!()
    };
    fs::write(dir.path().join("data"), "1 / 0").unwrap();
    fs::write(dir.path().join("text"), "\"note\"").unwrap();
    assert_eq!(
        eval.observe(details).unwrap_err().kind(),
        ErrorKind::DivisionByZero
    );
    assert!(matches!(eval.observe(message).unwrap(), View::String(s) if &*s == "note"));
}

#[test]
fn shared_groups_expand_per_path_but_back_edges_are_invalid() {
    let input = "{
        a: group, b: group, next: case,
    } where {
        group = { self: if true then group else {}, ok: case },
        case = arcanum { check: true },
    }";
    for mode in [Mode::Run, Mode::List] {
        let report = inspect(input, mode, None);
        assert_eq!(paths(&report), ["a.self", "a.ok", "b.self", "b.ok", "next"]);
        for i in [0, 2] {
            assert!(
                matches!(&report.entries[i].outcome, Outcome::Invalid(s) if s.contains("recursive"))
            );
        }
        assert!(inspect(input, mode, Some("a.ok")).is_success());
        assert!(!inspect(input, mode, Some("a.self.ok")).is_success());
    }
}

#[test]
fn fresh_branching_groups_stop_the_entire_traversal_and_cannot_report_partial_success() {
    let input = "{ ok: arcanum { check: true }, deep: more() }
        where { more = || { left: more(), right: more() } }";
    for mode in [Mode::Run, Mode::List] {
        let report = inspect(input, mode, None);
        assert_eq!(paths(&report), ["ok"]);
        assert_eq!(report.limit, Some(Limit::Depth));
        assert!(!report.is_success());
        assert!(inspect(input, mode, Some("ok")).is_success());
    }
}

#[test]
fn compact_graphs_with_exponentially_many_paths_have_a_total_work_limit() {
    // Only 41 different groups, but more than a trillion paths.
    let source = |left: &str| {
        format!(
            "branch(40) where {{
        branch = |n| if n == 0 then {{}} else
            ({{ {left}: child, b: child }} where {{ child = branch(n - 1) }}),
    }}"
        )
    };
    for (field, limit) in [("a", Limit::Visits), (&"a".repeat(1024), Limit::PathBytes)] {
        let report = inspect(&source(field), Mode::List, None);
        assert_eq!(report.limit, Some(limit));
        assert!(report.entries.is_empty());
        assert!(!report.is_success());
    }
}

#[test]
fn a_standalone_case_has_an_empty_path_and_empty_selections_do_not_pass() {
    for mode in [Mode::Run, Mode::List] {
        let single = inspect("arcanum { check: true }", mode, None);
        assert!(single.is_success());
        assert_eq!(paths(&single), [""]);
        let empty = inspect("{ a: {}, b: { nested: {} } }", mode, None);
        assert!(empty.entries.is_empty());
        assert!(!empty.is_success());
        let filtered = inspect("{ a: {}, b: arcanum { check: true } }", mode, Some("a"));
        assert!(!filtered.is_success());
    }
}

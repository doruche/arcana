use std::error::Error as _;

use arcana::{CollectionPolicy, Error, ErrorKind, View};

use super::Files;

fn sites(error: &Error) -> Vec<(&str, &str)> {
    error
        .context()
        .map(|frame| {
            let file = frame.path().unwrap().file_name().unwrap().to_str().unwrap();
            let source = frame
                .source_text()
                .slice(frame.note().range.clone())
                .unwrap();
            (file, source)
        })
        .collect()
}

#[test]
fn cached_failures_retain_only_their_own_portion_of_each_reference_chain() {
    for (contents, kind) in [
        (None, ErrorKind::Io),
        (Some(&b"\xff"[..]), ErrorKind::Decode),
        (Some(b"1 +"), ErrorKind::Parse),
        (Some(b"missing"), ErrorKind::Static),
        (Some(b"1 / 0"), ErrorKind::DivisionByZero),
    ] {
        let files = Files::new();
        if let Some(bytes) = contents {
            files.write("bad", bytes);
        }
        files.write("a", "<./shared>");
        files.write("b", "<./shared>");
        files.write("shared", "<./bad>");
        for order in [["a", "b"], ["b", "a"]] {
            let mut eval = files
                .entry("{ a: <./a>, b: <./b>, direct: <./bad>, shared: <./shared>, good: true }");
            let View::Record(root) = eval.observe(eval.root()).unwrap() else {
                panic!()
            };
            for name in order.into_iter().chain(order) {
                let reference = format!("<./{name}>");
                let error = eval.observe(root.get(name).unwrap()).unwrap_err();
                assert_eq!(error.kind(), kind, "{error}");
                assert!(error.path().unwrap().ends_with("bad"));
                assert_eq!(
                    sites(&error),
                    [
                        ("main.arc", reference.as_str()),
                        (name, "<./shared>"),
                        ("shared", "<./bad>")
                    ]
                );
            }
            let shared = eval.observe(root.get("shared").unwrap()).unwrap_err();
            let direct = eval.observe(root.get("direct").unwrap()).unwrap_err();
            assert!(matches!(
                eval.observe(root.get("good").unwrap()),
                Ok(View::Boolean(true))
            ));
            drop(eval);
            assert_eq!(
                sites(&shared),
                [("main.arc", "<./shared>"), ("shared", "<./bad>")]
            );
            assert_eq!(sites(&direct), [("main.arc", "<./bad>")]);
            assert_eq!(direct.diagnostics(), shared.diagnostics());
            if kind == ErrorKind::Io {
                assert!(direct.source().unwrap().is::<std::io::Error>());
                assert!(direct.diagnostics().is_empty());
                assert!(direct.source_text().is_none());
            }
        }
    }
}

#[test]
fn a_shared_cycle_tracks_reentry_independently_of_the_enclosing_comparison() {
    let files = Files::new();
    files.write("a", "<./b>");
    files.write("b", "<./a>");
    for (first, other) in [("a", "b"), ("b", "a")] {
        let to_first: &str = &format!("<./{first}>");
        let to_other: &str = &format!("<./{other}>");
        let comparison = format!("[{to_first}] == [0]");
        let mut eval = files.entry(&format!("[{comparison}, {to_other}]"));
        let View::List(items) = eval.observe(eval.root()).unwrap() else {
            panic!()
        };
        let mut failure = |i| eval.observe(items.get(i).unwrap()).unwrap_err();
        let error = failure(0);
        assert_eq!(error.kind(), ErrorKind::CyclicDemand);
        assert!(error.path().unwrap().ends_with(first));
        assert_eq!(
            sites(&error),
            [
                ("main.arc", comparison.as_str()),
                ("main.arc", to_first),
                (first, to_other),
                (other, to_first)
            ]
        );
        let direct = failure(1);
        assert_eq!(direct.path(), error.path());
        assert_eq!(sites(&direct), [("main.arc", to_other), (other, to_first)]);
        assert_eq!(sites(&failure(0)), sites(&error));
    }
}

#[test]
fn repeated_missing_paths_report_the_current_spelling_and_source_position() {
    let files = Files::new();
    let mut eval = files.entry("\u{feff}[<./missing>,\r\n  <./missing>, \"unrelated\"]");
    let View::List(items) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    for (i, expected) in [(1, "2:3"), (0, "1:2"), (1, "2:3")] {
        let error = eval.observe(items.get(i).unwrap()).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Io);
        assert_eq!(sites(&error), [("main.arc", "<./missing>")]);
        assert!(
            error
                .to_string()
                .ends_with(&format!("main.arc:{expected}: note: referenced here"))
        );
        assert!(!format!("{error:?}").contains("unrelated"));
        assert!(!format!("{:?}", error.context().next().unwrap()).contains("unrelated"));
    }
    let mut invalid = files.entry("<>");
    let error = invalid.observe(invalid.root()).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::InvalidReference);
    assert_eq!(error.diagnostics()[0].range, 0..2);
    assert_eq!(error.context().count(), 0);
}

#[test]
fn a_retained_handle_starts_its_own_demand_path() {
    let files = Files::new();
    files.write(
        "lib",
        "{ item: bad, list: [bad], token: arcanum bad } where { bad = <./missing> }",
    );
    let mut eval = files.entry("[<./lib>.item, <./lib>.list[0], decipher <./lib>.token, <./lib>]");
    let View::List(items) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    for (i, expression) in ["<./lib>.item", "<./lib>.list[0]", "decipher <./lib>.token"]
        .into_iter()
        .enumerate()
    {
        let error = eval.observe(items.get(i).unwrap()).unwrap_err();
        assert_eq!(
            sites(&error),
            [("main.arc", expression), ("lib", "<./missing>")]
        );
    }
    let View::Record(lib) = eval.observe(items.get(3).unwrap()).unwrap() else {
        panic!()
    };
    let error = eval.observe(lib.get("item").unwrap()).unwrap_err();
    assert_eq!(sites(&error), [("lib", "<./missing>")]);
}

#[test]
fn delayed_arguments_can_cross_back_into_the_calling_unit() {
    let files = Files::new();
    files.write("use", "|x| x");
    files.write("fail", "|x| x + 1");
    files.write("add", "|x| 1 + x");
    files.write("index", "|x| [1][x]");
    let mut eval = files
        .entry("[<./use>(x), x, <./fail>(false), <./add>(x), <./index>(x)] where { x = 1 / 0 }");
    let View::List(items) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    let mut failure = |i| eval.observe(items.get(i).unwrap()).unwrap_err();
    let argument = failure(0);
    assert_eq!(sites(&argument), [("main.arc", "<./use>(x)"), ("use", "x")]);
    assert_eq!(argument.kind(), ErrorKind::DivisionByZero);
    assert!(argument.path().unwrap().ends_with("main.arc"));
    assert!(sites(&failure(1)).is_empty());
    let body = failure(2);
    assert_eq!(sites(&body), [("main.arc", "<./fail>(false)")]);
    assert!(body.path().unwrap().ends_with("fail"));
    assert_eq!(
        sites(&failure(3)),
        [("main.arc", "<./add>(x)"), ("add", "x")]
    );
    assert_eq!(
        sites(&failure(4)),
        [("main.arc", "<./index>(x)"), ("index", "x")]
    );
}

#[test]
fn only_the_pending_call_explains_a_failed_operand() {
    let files = Files::new();
    files.write("id", "|x| x");
    let mut eval = files.entry("[<./id>(1) + <./id>(bad), bad] where { bad = <./missing> }");
    let View::List(items) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    let error = eval.observe(items.get(0).unwrap()).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Io);
    assert_eq!(
        sites(&error),
        [
            ("main.arc", "<./id>(bad)"),
            ("id", "x"),
            ("main.arc", "<./missing>"),
        ]
    );
    let direct = eval.observe(items.get(1).unwrap()).unwrap_err();
    assert_eq!(sites(&direct), [("main.arc", "<./missing>")]);
}

#[test]
fn a_forwarded_argument_and_a_local_alias_keep_their_own_origins() {
    let files = Files::new();
    let body = "|x| ({ direct: x, alias: y } where { y = x })";
    files.write("wrap", body);
    let mut eval = files.entry("<./wrap>(1 / 0)");
    let View::Record(fields) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    let direct = fields.get("direct").unwrap();
    let alias = fields.get("alias").unwrap();
    let origin = eval.origin(direct).unwrap();
    assert!(origin.path().unwrap().ends_with("main.arc"));
    assert_eq!(origin.source_text().slice(origin.range()), Some("1 / 0"));
    let local = eval.origin(alias).unwrap();
    assert!(local.path().unwrap().ends_with("wrap"));
    assert_eq!(local.range().start, body.rfind('x').unwrap());

    let via = eval.observe(alias).unwrap_err();
    assert_eq!(via.kind(), ErrorKind::DivisionByZero);
    assert!(via.path().unwrap().ends_with("main.arc"));
    assert_eq!(sites(&via), [("wrap", "x")]);
    assert_eq!(via.context().next().unwrap().note().range, local.range());
    let cause = eval.observe(direct).unwrap_err();
    assert_eq!(cause.diagnostics(), via.diagnostics());
    assert!(sites(&cause).is_empty());
}

#[test]
fn a_deferred_conditional_has_an_origin_distinct_from_the_selected_branch() {
    let files = Files::new();
    let source = "[x, if true then x else null, if true then 1 / 0 else null]
                  where { x = arcanum (if false then 0 else 007) }";
    let mut eval = files.entry(source);
    let View::List(items) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    let [direct, branch, bad] = [0, 1, 2].map(|i| items.get(i).unwrap());
    let origin = |v| &source[eval.origin(v).unwrap().range()];
    assert_eq!(origin(direct), "arcanum (if false then 0 else 007)");
    assert_eq!(origin(branch), "if true then x else null");
    assert_eq!(origin(bad), "if true then 1 / 0 else null");

    let error = eval.observe(bad).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::DivisionByZero);
    assert_eq!(&source[error.diagnostics()[0].range.clone()], "1 / 0");
    let [via, original] = [branch, direct].map(|v| {
        let View::Arcanum(token) = eval.observe(v).unwrap() else {
            panic!()
        };
        token
    });
    assert_eq!(via.identity(), original.identity());
    let payload = via.payload();
    assert_eq!(
        &source[eval.origin(payload).unwrap().range()],
        "if false then 0 else 007"
    );
    assert!(matches!(eval.observe(payload), Ok(View::Number(n)) if n.as_i64() == Some(7)));
}

#[test]
fn reentry_reports_the_whole_suspended_definition_after_branch_selection() {
    let files = Files::new();
    let source = "[x, x] where { x = if true then (if false then 0 else x) else null }";
    let mut eval = files.entry(source);
    eval.set_collection_policy(CollectionPolicy::Stress);
    let View::List(items) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    for i in [1, 0] {
        let handle = items.get(i).unwrap();
        let error = eval.observe(handle).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::CyclicDemand);
        let range = error.diagnostics()[0].range.clone();
        assert_eq!(
            &source[range.clone()],
            "if true then (if false then 0 else x) else null"
        );
        assert_eq!(eval.origin(handle).unwrap().range(), range);
        assert!(sites(&error).is_empty());
        eval.collect_garbage();
    }
}

#[test]
fn a_file_root_and_its_demand_for_a_foreign_argument_have_distinct_locations() {
    let files = Files::new();
    let source = "if false then <./missing> else <./use>(1 / 0)";
    files.write("use", "|x| if true then x else 0");
    let mut eval = files.entry(source);
    let root = eval.root();
    let error = eval.observe(root).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::DivisionByZero);
    assert_eq!(&source[eval.origin(root).unwrap().range()], source);
    assert_eq!(&source[error.diagnostics()[0].range.clone()], "1 / 0");
    assert_eq!(
        sites(&error),
        [("main.arc", "<./use>(1 / 0)"), ("use", "x")]
    );
}

#[test]
fn local_call_notes_follow_the_delayed_expression() {
    let files = Files::new();
    let mut eval = files.entry(
        "[fail(), if true then fail() else 0, fail() where {}, (fail()), id(fail())]
         where { fail = || 1 / 0, id = |x| x }",
    );
    let View::List(items) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    let mut failure = |i| {
        let error = eval.observe(items.get(i).unwrap()).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::DivisionByZero);
        error
    };
    // Grouping preserves the call. A branch or a where body enters the
    // call without delaying it separately.
    for i in [0, 3] {
        assert_eq!(sites(&failure(i)), [("main.arc", "fail()")]);
    }
    for i in [1, 2] {
        assert!(sites(&failure(i)).is_empty());
    }
    assert_eq!(
        sites(&failure(4)),
        [("main.arc", "id(fail())"), ("main.arc", "fail()")]
    );
}

#[test]
fn crossing_a_unit_boundary_adds_no_return_steps_or_budget_cost() {
    let files = Files::new();
    let body = "|n, f, g| if n == 0 then true else f(n - 1, g, f)";
    files.write("remote", body);
    let mut eval = files.entry(&format!(
        "[local, remote, local(100, local, local), local(100, remote, local)]
         where {{ local = {body}, remote = <./remote> }}"
    ));
    let View::List(items) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    // Load both functions before comparing the two runs of the same body.
    for i in [0, 1] {
        assert!(matches!(
            eval.observe(items.get(i).unwrap()),
            Ok(View::Function)
        ));
    }
    let mut cost = |i| {
        let before = eval.statistics().steps;
        let mut budget = usize::MAX;
        let view = eval.observe_with_budget(items.get(i).unwrap(), &mut budget);
        assert!(matches!(view, Ok(Some(View::Boolean(true)))));
        (eval.statistics().steps - before, usize::MAX - budget)
    };
    assert_eq!(cost(2), cost(3));
}

#[test]
fn alternating_tail_calls_keep_stack_depth_and_failure_context_bounded() {
    let files = Files::new();
    files.write("even", "|n| if n == 0 then true else <./odd>(n - 1)");
    files.write("odd", "|n| if n == 0 then 1 / 0 else <./even>(n - 1)");
    let mut eval = files.entry("[<./even>(10000), <./even>(10001)]");
    let View::List(items) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    assert!(matches!(
        eval.observe(items.get(0).unwrap()),
        Ok(View::Boolean(true))
    ));
    let error = eval.observe(items.get(1).unwrap()).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::DivisionByZero);
    assert!(error.path().unwrap().ends_with("odd"));
    let stats = eval.statistics();
    assert!(stats.peak_stack_depth < 16, "{stats:?}");
    assert_eq!(
        sites(&error),
        [("main.arc", "<./even>(10001)"), ("even", "<./odd>(n - 1)")]
    );
}

#[test]
fn a_retry_keeps_the_callers_of_a_shared_failure_separate() {
    let files = Files::new();
    files.write("a", "|n, x| if n == 0 then x else <./b>(n - 1, x)");
    files.write("b", "|n, x| <./a>(n - 1, x)");
    let mut eval = files.entry("[<./a>(20, bad), <./b>(1, bad), bad] where { bad = 1 / 0 }");
    eval.set_collection_policy(CollectionPolicy::Stress);
    let View::List(items) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    let [first, other, direct] = [0, 1, 2].map(|i| items.get(i).unwrap());
    let mut budget = 100;
    assert!(
        eval.observe_with_budget(first, &mut budget)
            .unwrap()
            .is_none()
    );
    eval.collect_garbage();
    for (item, call) in [(other, "<./b>(1, bad)"), (first, "<./a>(20, bad)")] {
        let error = eval.observe(item).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::DivisionByZero);
        assert_eq!(
            sites(&error),
            [("main.arc", call), ("b", "<./a>(n - 1, x)"), ("a", "x")]
        );
    }
    assert!(sites(&eval.observe(direct).unwrap_err()).is_empty());
}

#[test]
fn pending_additions_retain_a_long_path_that_can_be_dropped_iteratively() {
    let files = Files::new();
    files.write("odd", "|n| 1 + <./even>(n - 1)");
    files.write("even", "|n| if n == 0 then 1 / 0 else 1 + <./odd>(n - 1)");
    let mut eval = files.entry("<./even>(10000)");
    let error = eval.observe(eval.root()).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::DivisionByZero);
    drop(eval);
    drop(files);
    assert_eq!(error.context().count(), 10_001);
    let full = format!("{error:#}");
    assert_eq!(full.lines().count(), 10_002);
    let short = error.to_string();
    assert_eq!(short.lines().count(), 10);
    assert!(short.contains("9993 intervening locations omitted"));
    assert!(short.lines().take(5).eq(full.lines().take(5)));
    assert!(short.lines().rev().take(4).eq(full.lines().rev().take(4)));
}

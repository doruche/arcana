//! End-to-end tests through the installed command interface.

use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use tempfile::tempdir;

fn run(dir: &Path, args: &[&str], status: i32) -> (String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_arcana"))
        .env_remove("CLICOLOR_FORCE")
        .current_dir(dir)
        .args(args)
        .output()
        .unwrap();
    check(output, status)
}

fn check(output: Output, status: i32) -> (String, String) {
    assert_eq!(output.status.code(), Some(status), "{output:?}");
    (
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

#[test]
fn default_entry_uses_the_nearest_project_and_its_local_names() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    run(root, &["new", "app"], 0);
    let app = root.join("app");
    let (out, err) = run(&app.join("tests"), &["test"], 0);
    assert_eq!(out, "PASS     answer\n1 passed, 0 failed\n");
    assert!(err.is_empty());
    fs::write(app.join("main.arc"), "{ answer: 13 }").unwrap();
    let (out, err) = run(&app, &["test"], 1);
    assert_eq!(out, "0 passed, 1 failed\n");
    assert!(err.contains("FAIL     answer"));
    assert!(err.contains("main.arc:2:13"), "{err}");
    assert!(err.contains("actual    13"));
    assert!(err.contains("expected  42"));

    run(&app, &["new", "child"], 0);
    let child = app.join("child");
    fs::write(child.join("arcana.toml"), "dependencies.parent.path = '..'").unwrap();
    fs::write(
        child.join("tests/main.arc"),
        "{ nested: <test/main.arc>.equal(<parent/main.arc>.answer, 13) }",
    )
    .unwrap();
    let (out, err) = run(&child.join("tests"), &["test"], 0);
    assert_eq!(out, "PASS     nested\n1 passed, 0 failed\n");
    assert!(err.is_empty());
}

#[test]
fn a_standalone_file_needs_no_project_and_only_the_selected_branch_is_demanded() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let suite = "{
        猫: {
            é: t.assert(true),
            other: t.assert(1 / 0),
            malformed: arcanum <./missing>,
        },
        unseen: <./absent.arc>,
    } where { t = <test/main.arc> }";
    fs::write(root.join("suite"), suite).unwrap();
    let (out, err) = run(root, &["test", "--filter", "猫.e\u{301}", "suite"], 0);
    assert_eq!(out, "PASS     猫.é\n1 passed, 0 failed\n");
    assert!(err.is_empty());
    let (out, err) = run(root, &["test", "suite", "-q", "--filter", "猫.é"], 0);
    assert_eq!(out, "1 passed, 0 failed\n");
    assert!(err.is_empty());

    let list = ["test", "suite", "--list", "--filter", "猫"];
    let (out, err) = run(root, &list, 0);
    assert_eq!(out, "猫.é\n猫.other\n猫.malformed\n3 tests\n");
    assert!(err.is_empty());
    let (out, err) = run(
        root,
        &["test", "suite", "--list", "--filter", "猫", "-q"],
        0,
    );
    assert_eq!(out, "猫.é\n猫.other\n猫.malformed\n");
    assert!(err.is_empty());

    let (out, err) = run(root, &["test", "suite", "--list"], 1);
    assert!(out.ends_with("3 tests, 1 error\n"));
    assert!(err.contains("ERROR    unseen"));
    assert!(err.contains("absent.arc"));
    assert!(!err.contains("division by zero"));
    assert!(!err.contains("missing"));
}

#[test]
fn failures_are_distinct_from_errors_and_invalid_cases_including_under_quiet() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("main.arc"), "{ group: <./cases.arc> }").unwrap();
    fs::write(
        root.join("cases.arc"),
        "{
        first: test.equal([1, 2], [1, 3]),
        invalid: test.assert(1),
        broken: test.assert(<./divide.arc>),
        last: test.assert(true),
    } where { test = <test/main.arc> }",
    )
    .unwrap();
    fs::write(root.join("divide.arc"), "1 / 0").unwrap();
    let (out, err) = run(root, &["test", "--quiet", "main.arc"], 1);
    assert_eq!(out, "1 passed, 1 failed, 1 error, 1 invalid\n");
    for text in [
        "FAIL     group.first",
        "cases.arc:2:16",
        "actual    [1, 2]",
        "expected  [1, 3]",
        "INVALID  group.invalid",
        "expected a Boolean 'check', found number",
        "ERROR    group.broken",
        "divide.arc:1:1: error: division by zero",
        "cases.arc:4:29: note: referenced here",
    ] {
        assert!(err.contains(text), "missing {text:?} in {err}");
    }
}

#[test]
fn optional_diagnostics_are_bounded_and_cannot_reverse_a_failure() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::write(
        root.join("suite"),
        r#"{
        failed: arcanum {
            check: false,
            message: "outside\nrange",
            details: {
                token: [a, a, arcanum 0],
                cycle: cycle,
                broken: 1 / 0,
                many: [1, 2, 3, 4, 5, 6, 7, 8, 9],
                text: "猫",
            },
        },
        short: <test/main.arc>.equal([1, more()], [false, 3]),
        other: arcanum { check: false, message: 1 / 0, details: false },
        ok: arcanum { check: true, message: 1 / 0, details: <./absent> },
    } where { cycle = [cycle], a = arcanum (1 / 0), more = || more() }"#,
    )
    .unwrap();
    let (out, err) = run(root, &["test", "suite"], 1);
    assert_eq!(out, "PASS     ok\n1 passed, 3 failed\n");
    assert!(!err.contains("absent"));
    for text in [
        r#""outside\nrange""#,
        "[<Arcanum #1>, <Arcanum #1>, <Arcanum #2>]",
        "<cycle>",
        "<error: DivisionByZero>",
        "[1, 2, 3, 4, 5, 6, 7, 8, …]",
        "\"猫\"",
        "actual    [1, <step limit>]",
        "expected  [false, 3]",
        "details   false",
    ] {
        assert!(err.contains(text), "missing {text:?} in {err}");
    }
}

#[test]
fn invalid_usage_missing_selection_and_bad_entries_cannot_silently_pass() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::write(root.join("suite"), "{ a: {}, b: arcanum { check: true } }").unwrap();
    fs::write(root.join("broken"), "1 +").unwrap();
    let (out, err) = run(root, &["test"], 1);
    assert!(out.is_empty());
    assert!(err.contains("no arcana.toml"));
    for raw in ["", "a..b", "true", "a."] {
        let (out, err) = run(root, &["test", "suite", "--filter", raw], 2);
        assert!(out.is_empty());
        assert!(err.contains("--filter"));
    }
    for (args, message) in [
        (&["test", "suite", "--filter", "a"][..], "no tests found"),
        (
            &["test", "suite", "--filter", "missing"],
            "no test or group named 'missing'",
        ),
        (&["test", "suite", "--filter", "b.x"], "inside a test case"),
        (&["test", "broken"], "broken:1:"),
        (&["test", "missing.arc"], "missing.arc"),
    ] {
        let (_, err) = run(root, args, 1);
        assert!(err.contains(message), "{args:?}: {err}");
    }
    run(root, &["init"], 0);
    let (_, err) = run(root, &["test"], 1);
    assert!(err.contains("main.arc"), "{err}");
    fs::write(root.join("arcana.toml"), "dependencies.test.path = '.'").unwrap();
    let (_, err) = run(root, &["test"], 1);
    assert!(err.contains("reserved"), "{err}");
    // Explicit files defer reading the manifest until a local name is required.
    let (out, _) = run(root, &["test", "suite"], 0);
    assert!(out.contains("PASS     b"));
}

#[test]
fn installed_command_runs_a_new_project_with_its_own_library() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    let bin = root.join("bin");
    let library = root.join("lib/arcana/test");
    fs::create_dir_all(&bin).unwrap();
    fs::create_dir_all(&library).unwrap();
    let binary = Path::new(env!("CARGO_BIN_EXE_arcana"));
    let installed = bin.join(binary.file_name().unwrap());
    fs::copy(binary, &installed).unwrap();
    for file in ["main.arc", "arcana.toml"] {
        fs::copy(
            arcana_project::library_root().join("test").join(file),
            library.join(file),
        )
        .unwrap();
    }
    let invoke = |cwd: &Path, args: &[&str]| {
        Command::new(&installed)
            .env_remove("CLICOLOR_FORCE")
            .current_dir(cwd)
            .args(args)
            .output()
            .unwrap()
    };
    check(invoke(root, &["new", "app"]), 0);
    let project = root.join("app");
    let (out, err) = check(invoke(&project, &["test"]), 0);
    assert!(out.contains("PASS     answer"));
    assert!(err.is_empty());
    fs::write(library.join("main.arc"), "{}").unwrap();
    let (_, err) = check(invoke(&project, &["test"]), 1);
    assert!(err.contains("equal"), "{err}");
}

#[test]
fn exceeding_a_traversal_limit_cannot_print_a_successful_partial_report() {
    let dir = tempdir().unwrap();
    let root = dir.path();
    fs::write(
        root.join("suite"),
        "{
        ok: arcanum { check: true }, deep: more(),
    } where { more = || { left: more(), right: more() } }",
    )
    .unwrap();
    for args in [&["test", "suite"][..], &["test", "suite", "--list"]] {
        let (out, err) = run(root, args, 1);
        assert!(out.is_empty());
        assert!(err.contains("traversal stopped"), "{err}");
    }
    let (out, err) = run(root, &["test", "suite", "--filter", "ok"], 0);
    assert!(out.contains("1 passed"));
    assert!(err.is_empty());
}

#[test]
fn a_preview_abandons_exponential_growth_and_keeps_other_details() {
    let dir = tempdir().unwrap();
    fs::write(
        dir.path().join("suite"),
        r#"{
            first: test.equal([1, grow(22)], [2, null]),
            second: test.equal([1, square(17)], [3, true]),
            other: test.assert(true),
        } where {
            test = <test/main.arc>,
            grow = |n| if n == 0 then "a" else (cat([x,x]) where { x = grow(n-1) }),
            cat = <core/string.arc>.concat,
            square = |n| if n == 0 then 2 else (x * x where { x = square(n-1) }),
        }"#,
    )
    .unwrap();
    let (out, err) = run(dir.path(), &["test", "suite"], 1);
    assert_eq!(out, "PASS     other\n1 passed, 2 failed\n");
    assert_eq!(
        err.matches("actual    [1, <step limit>]").count(),
        2,
        "{err}"
    );
    assert!(err.contains("expected  [2, null]"), "{err}");
    assert!(err.contains("expected  [3, true]"), "{err}");
}

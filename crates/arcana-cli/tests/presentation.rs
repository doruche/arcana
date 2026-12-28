//! Presentation is a CLI concern. Exercise the executable with redirected streams.

pub mod support;

use std::fs;
use std::io::Write;

use tempfile::tempdir;

use support::{checked as run, cli};

fn plain(output: &str) -> String {
    let mut stripped = anstream::StripStream::new(Vec::new());
    stripped.write_all(output.as_bytes()).unwrap();
    String::from_utf8(stripped.into_inner()).unwrap()
}

#[test]
fn explicit_color_wins_over_the_environment_even_for_clap_exits() {
    for args in [
        &["--color", "always", "--help"][..],
        &["test", "--color=always", "--help"],
    ] {
        let (help, err) = run(cli(args).env("NO_COLOR", "1"), b"", 0);
        assert!(err.is_empty());
        assert!(help.contains("\x1b["));
        assert!(plain(&help).contains("--color"));
    }
    for mode in ["always", "never"] {
        let (_, error) = run(
            cli(&["test", "--color", mode, "--unknown"]).env("CLICOLOR_FORCE", "1"),
            b"",
            2,
        );
        assert_eq!(error.contains("\x1b["), mode == "always");
        assert!(plain(&error).contains("--unknown"));
    }
    // A subcommand can override a global option supplied by a shell alias.
    let (help, _) = run(
        &mut cli(&["--color=always", "test", "--color", "never", "--help"]),
        b"",
        0,
    );
    assert!(!help.contains('\x1b'));
    let (_, error) = run(
        &mut cli(&["--color", "never", "check", "--color=always"]),
        b"",
        2,
    );
    assert!(error.contains("\x1b["));
}

#[test]
fn redirected_diagnostics_default_to_compact_and_respect_color_overrides() {
    let compact = "<stdin>:1:1: error: unbound name 'unknown'\n";
    for command in [
        &mut cli(&["check", "-"]),
        cli(&["--color=auto", "check", "-"])
            .env("NO_COLOR", "1")
            .env("CLICOLOR_FORCE", "1"),
        cli(&["check", "--color=never", "-"]).env("CLICOLOR_FORCE", "1"),
    ] {
        let (out, err) = run(command, b"unknown", 1);
        assert!(out.is_empty());
        assert_eq!(err, compact);
    }
    for command in [
        cli(&["check", "-", "--color", "always"]).env("NO_COLOR", "1"),
        cli(&["check", "-"]).env("CLICOLOR_FORCE", "1"),
    ] {
        let (_, err) = run(command, b"unknown", 1);
        assert!(err.contains("\x1b[31m"));
        assert!(plain(&err).contains("1 │ unknown"));
    }
}

fn check(input: &[u8]) -> String {
    let (out, err) = run(&mut cli(&["--color=always", "check", "-"]), input, 1);
    assert!(out.is_empty());
    plain(&err)
}

#[test]
fn snippets_use_original_scalar_coordinates_and_display_widths() {
    let input = "\u{feff}{\r\n  城市: bad,\r  城市: other\r\n}";
    let diagnostics = check(input.as_bytes());
    for text in [
        "<stdin>:2:7",
        "2 │   城市: bad,",
        "duplicate field '城市'",
        "<stdin>:3:3",
        "first field '城市' is here",
        "3 │   城市: other",
        "━━━━",
        "<stdin>:3:7",
    ] {
        assert!(
            diagnostics.contains(text),
            "{text:?} missing in {diagnostics}"
        );
    }
    assert!(!diagnostics.contains(['\u{feff}', '\r']));
    let diagnostics = check("\t猫 + name".as_bytes());
    assert!(diagnostics.contains("<stdin>:1:6"));
    assert!(diagnostics.contains("1 │     猫 + name"));
    let diagnostics = check(b"|x, x| missing");
    assert!(diagnostics.contains("<stdin>:1:5"));
    assert!(diagnostics.contains("first parameter 'x' is here"));
}

#[test]
fn excerpts_handle_empty_input_trailing_newlines_and_undecodable_bytes() {
    assert!(check(b"").contains("<stdin>:1:1"));
    for input in [b"1 +\r\n".as_slice(), b"1 +\n", b"1 +\r"] {
        let diagnostic = check(input);
        assert!(diagnostic.contains("<stdin>:2:1"), "{diagnostic}");
        assert!(diagnostic.contains("1 │ 1 +"), "{diagnostic}");
    }
    let diagnostic = check(b"x\xff");
    assert!(diagnostic.contains("invalid UTF-8 input"));
    assert!(diagnostic.contains("<stdin>:1..2"));
}

#[test]
fn distant_notes_and_very_long_lines_keep_their_locations() {
    let diagnostic = check(b"{ x: 1,\n\n\n\n\n\n\n  x: 2 }");
    assert!(diagnostic.contains("<stdin>:8:3"));
    assert!(diagnostic.contains("first field 'x' is here"));
    assert!(diagnostic.contains("<stdin>:1:3"));
    let input = format!("{{ x: 1,{}x: 2 }}", " ".repeat(10000));
    let diagnostic = check(input.as_bytes());
    assert!(diagnostic.contains("<stdin>:1:10008"), "{diagnostic}");
    assert!(diagnostic.contains("<stdin>:1:3"));
    assert!(diagnostic.len() < 500);
}

#[test]
fn source_control_characters_are_visible_instead_of_styling_the_terminal() {
    let (_, err) = run(
        &mut cli(&["check", "-", "--color=always"]),
        b"\"\x1b[43m\" + missing",
        1,
    );
    assert!(!err.contains("\x1b[43m"));
    assert!(plain(&err).contains("␛[43m"));
}

#[test]
fn explicit_errors_keep_one_label_and_do_not_change_terminal_styles() {
    let dir = tempdir().unwrap();
    fs::write(
        dir.path().join("suite.arc"),
        r#"<test/main.arc>.assert(core.error(message)) where {
            core = <core/main.arc>,
            message = "bad\n项\r\t\u{1b}[45m!",
        }"#,
    )
    .unwrap();
    for mode in ["never", "always"] {
        let (_, err) = run(
            cli(&["test", "suite.arc", "--color", mode]).current_dir(dir.path()),
            b"",
            1,
        );
        assert!(!err.contains("\x1b[45m"));
        assert!(!err.contains(['\r', '\t']));
        let text = plain(&err);
        assert!(text.contains(r"bad\n项\r\t\u{1b}[45m!"), "{text}");
        assert!(text.contains("suite.arc:1:"), "{text}");
    }
}

#[test]
fn command_and_manifest_errors_have_distinct_context() {
    let dir = tempdir().unwrap();
    let cwd = dir.path();
    let (_, err) = run(cli(&["test", "--color=always"]).current_dir(cwd), b"", 1);
    assert!(err.contains("\x1b["));
    assert!(plain(&err).contains("error: no arcana.toml"));
    let (_, err) = run(
        cli(&["test", "--color=always"])
            .arg(cwd.canonicalize().unwrap())
            .current_dir(cwd),
        b"",
        1,
    );
    assert!(plain(&err).contains("error: .: expected a regular file"));
    fs::write(cwd.join("arcana.toml"), "dependencies.test.path = '.'").unwrap();
    for args in [
        &["--color=always", "resolve", "<world/main.arc>"][..],
        &["test", "--color=always"],
    ] {
        let (_, err) = run(cli(args).current_dir(cwd), b"", 1);
        let err = plain(&err);
        assert!(err.contains("arcana.toml:1:14"), "{err}");
        assert!(err.contains("1 │ dependencies.test.path = '.'"));
        assert!(err.contains("reserved"));
    }
}

#[test]
fn test_reports_connect_assertions_values_and_cross_file_demands() {
    let dir = tempdir().unwrap();
    let cwd = dir.path();
    fs::write(
        cwd.join("suite.arc"),
        "{
    group: {
        first: t.equal([1, 3], [1, 2]),
        invalid: t.assert(42),
        broken: t.assert(<./divide.arc>),
        funcs: t.equal(|| 0, || 1),
        mixed: t.equal(1, true),
        ok: t.assert(true),
    },
} where { t = <test/main.arc> }",
    )
    .unwrap();
    fs::write(cwd.join("divide.arc"), "1 / 0").unwrap();
    let (out, err) = run(
        cli(&["test", "suite.arc", "--color=always"]).current_dir(cwd),
        b"",
        1,
    );
    assert!(out.contains("\x1b[32m"));
    assert!(err.contains("\x1b[31m"));
    assert!(err.contains("\x1b[33m"));
    assert!(plain(&out).contains("PASS     group.ok"));
    assert!(plain(&out).ends_with("1 passed, 2 failed, 2 errors, 1 invalid\n"));
    let err = plain(&err);
    for text in [
        "FAIL     group.first",
        "suite.arc:3:16",
        "t.equal([1, 3], [1, 2])",
        "actual    [1, 3]",
        "expected  [1, 2]",
        "INVALID  group.invalid",
        "expected a Boolean 'check', found number",
        "ERROR    group.broken",
        "divide.arc:1:1",
        "1 │ 1 / 0",
        "division by zero",
        "referenced here at suite.arc:5:26",
        "ERROR    group.funcs",
        "cannot compare functions",
        "test case at suite.arc:6:16",
        "FAIL     group.mixed",
        "suite.arc:7:16",
        "actual    1",
        "expected  true",
    ] {
        assert!(err.contains(text), "{text:?} missing in {err}");
    }
}

#[test]
fn data_streams_stay_plain_even_when_diagnostics_are_colored() {
    let dir = tempdir().unwrap();
    let cwd = dir.path();
    let (created, _) = run(
        cli(&["--color=always", "new", "demo"]).current_dir(cwd),
        b"",
        0,
    );
    assert!(created.contains("\x1b[32m"));
    let project = cwd.join("demo");
    for args in [
        &["test", "--list", "-q"][..],
        &["resolve", "<./main.arc>"],
        &["inspect", "tokens", "main.arc"],
        &["inspect", "ast", "main.arc"],
        &["inspect", "bound", "main.arc"],
        &["inspect", "computation", "main.arc"],
    ] {
        let (expected, _) = run(cli(args).current_dir(&project), b"", 0);
        let (out, err) = run(
            cli(&["--color=always"]).args(args).current_dir(&project),
            b"",
            0,
        );
        assert!(err.is_empty());
        assert!(!out.is_empty());
        assert!(!out.contains('\x1b'));
        assert_eq!(out, expected, "{args:?}");
    }
    let (out, err) = run(
        &mut cli(&["inspect", "tokens", "--color=always", "-"]),
        b"[1 2]",
        1,
    );
    assert!(!out.contains('\x1b'));
    assert!(err.contains("\x1b["));
}

#[cfg(unix)]
#[test]
fn paths_are_escaped_in_diagnostics_and_preserved_for_file_lookup_and_resolution() {
    let dir = tempdir().unwrap();
    let cwd = dir.path();
    let name = "two\nlines.arc";
    let reference = format!("<./{name}>");
    let invoke = |args: &[&str], status| {
        run(
            cli(&["--color", "never"]).args(args).current_dir(cwd),
            b"",
            status,
        )
    };
    for args in [["check", name], ["test", name], ["resolve", &reference]] {
        let (out, err) = invoke(&args, 1);
        assert!(out.is_empty());
        assert_eq!(err.lines().count(), 1, "{err}");
        assert!(err.contains(r"two\nlines.arc"), "{err}");
    }

    let file = cwd.join(name);
    fs::write(&file, "arcanum { check: false }").unwrap();
    let (out, err) = invoke(&["resolve", &reference], 0);
    assert_eq!(out, format!("{}\n", file.canonicalize().unwrap().display()));
    assert!(err.is_empty());

    let (_, err) = invoke(&["test", name], 1);
    assert_eq!(err.lines().count(), 2, "{err}");
    assert!(err.contains(r"two\nlines.arc:1:1"), "{err}");

    fs::write(&file, "unknown").unwrap();
    let (_, err) = invoke(&["check", name], 1);
    assert_eq!(err.lines().count(), 1, "{err}");
    assert!(err.contains(r"two\nlines.arc:1:1"), "{err}");
}

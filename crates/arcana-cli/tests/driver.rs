pub mod support;

use support::{checked, cli};

const CHECKED_STAGES: &[&[&str]] = &[
    &["check", "-"],
    &["inspect", "bound", "-"],
    &["inspect", "computation", "-"],
    &["inspect", "computation", "--full", "-"],
];

fn run(args: &[&str], input: &[u8], status: i32) -> (String, String) {
    checked(&mut cli(args), input, status)
}

#[test]
fn usage_requires_a_subcommand_and_the_right_arguments() {
    for args in [
        &[][..],
        &["check"],
        &["inspect"],
        &["inspect", "bound"],
        &["inspect", "bound", "--full", "-"],
        &["inspect", "unknown", "-"],
        &["resolve"],
    ] {
        let (out, err) = run(args, b"", 2);
        assert!(out.is_empty());
        assert!(!err.is_empty());
    }
}

#[test]
fn help_and_version_describe_the_binary() {
    let (help, _) = run(&["--help"], b"", 0);
    for command in ["new", "init", "test", "check", "inspect", "resolve"] {
        assert!(help.contains(command));
    }
    let (inspect, _) = run(&["inspect", "--help"], b"", 0);
    for stage in ["tokens", "ast", "bound", "computation"] {
        assert!(inspect.contains(stage));
    }
    let (version, _) = run(&["--version"], b"", 0);
    assert_eq!(
        version.trim(),
        concat!("arcana ", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn syntax_errors_stop_token_output_after_the_offending_lookahead() {
    let input = b"[1 2, <a>]";
    let (tokens, error) = run(&["inspect", "tokens", "-"], input, 1);
    let (ast, syntax) = run(&["inspect", "ast", "-"], input, 1);
    assert_eq!(
        tokens,
        "0..1\tLBracket\t\"[\"\n1..2\tNumberLiteral\t\"1\"\n3..4\tNumberLiteral\t\"2\"\n"
    );
    assert!(ast.is_empty());
    assert_eq!(error, syntax);
    assert!(error.contains("<stdin>:1:4:"));
}

#[test]
fn closing_the_inspection_pipe_keeps_the_frontend_status() {
    let inspect = |stage: &str, file: &str, status| {
        let (reader, writer) = std::io::pipe().unwrap();
        drop(reader);
        checked(cli(&["inspect", stage, file]).stdout(writer), b"", status).1
    };
    for stage in ["tokens", "ast", "bound", "computation"] {
        assert!(inspect(stage, "src/template/main.arc", 0).is_empty());
    }

    // Tokens can reach the pipe before the parser finds an error.
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("broken.arc");
    std::fs::write(&file, "[1 2]").unwrap();
    let file = file.to_str().unwrap();
    let (_, syntax) = run(&["check", file], b"", 1);
    assert_eq!(inspect("tokens", file, 1), syntax);
}

#[test]
fn invalid_utf8_uses_byte_ranges_without_scanning_partial_input() {
    for (input, range) in [
        (&b"x\xff where"[..], "1..2"),
        (&b"\xef\xbb\xbfwhere \xe7\x8c"[..], "9..11"),
    ] {
        let (tokens, error) = run(&["inspect", "tokens", "-"], input, 1);
        assert!(tokens.is_empty());
        assert!(error.contains(&format!("<stdin>:{range}")));
    }
}

#[test]
fn lexical_errors_use_original_locations_and_stop_scanning() {
    let input = "\u{feff}[\r\n城市,\r \n !, x, !]".as_bytes();
    let (tokens, error) = run(&["inspect", "tokens", "-"], input, 1);
    assert_eq!(
        error,
        "<stdin>:4:2: error: lexer does not yet support '!'\n"
    );
    assert!(!tokens.contains('x'));
}

#[test]
fn multiline_errors_preserve_locations_and_suppress_incomplete_tokens() {
    let input = "[// note\r\n\"\"\"\r\n  猫\\q\n  \"\"\"]".as_bytes();
    let (tokens, error) = run(&["inspect", "tokens", "-"], input, 1);
    assert_eq!(tokens, "0..1\tLBracket\t\"[\"\n");
    assert_eq!(error, "<stdin>:3:4: error: invalid string escape\n");
}

#[test]
fn check_is_silent_and_does_not_load_targets_or_evaluate() {
    for input in [
        "{ answer: 42, other: <./missing.arc> }",
        "x where { x = x }",
        "if true then 42 else decipher 0",
        "é where { e\u{301} = 42 }",
    ] {
        let (out, err) = run(&["check", "-"], input.as_bytes(), 0);
        assert!(out.is_empty() && err.is_empty(), "{input}");
    }
}

#[test]
fn syntax_inspection_skips_the_static_checks_required_by_both_irs() {
    let input = "\u{feff}{\r\n  城市: bad,\n  城市: other\r\n}".as_bytes();
    for mode in ["tokens", "ast"] {
        let (out, err) = run(&["inspect", mode, "-"], input, 0);
        assert!(!out.is_empty() && err.is_empty());
    }

    for args in CHECKED_STAGES {
        let (out, err) = run(args, input, 1);
        assert!(out.is_empty());
        assert_eq!(
            err,
            "<stdin>:2:7: error: unbound name 'bad'\n\
             <stdin>:3:3: error: duplicate field '城市'\n\
             <stdin>:2:3: note: first field '城市' is here\n\
             <stdin>:3:7: error: unbound name 'other'\n"
        );
    }

    // Lowering can discard this arm only after checking it.
    let (out, err) = run(
        &["inspect", "computation", "-"],
        b"if true then 007 else x",
        1,
    );
    assert!(out.is_empty());
    assert_eq!(err, "<stdin>:1:23: error: unbound name 'x'\n");
}

#[test]
fn earlier_frontend_errors_prevent_semantic_output() {
    for input in [&b"[unknown, 1 + ]"[..], b"[unknown, !]", b"x\xff"] {
        let (ast, syntax) = run(&["inspect", "ast", "-"], input, 1);
        assert!(ast.is_empty() && !syntax.contains("unbound"));
        for args in CHECKED_STAGES {
            let (out, err) = run(args, input, 1);
            assert_eq!(err, syntax);
            assert!(out.is_empty());
        }
    }
}

pub mod support;

use std::process::Output;

const CHECKED_STAGES: &[&[&str]] = &[
    &["check", "-"],
    &["inspect", "bound", "-"],
    &["inspect", "computation", "-"],
    &["inspect", "computation", "--full", "-"],
];

fn run(args: &[&str], bytes: &[u8]) -> Output {
    support::with_input(&mut support::cli(args), bytes)
}

#[test]
fn usage_requires_a_subcommand_and_the_right_arguments() {
    for args in [
        &[][..],
        &["check"],
        &["inspect", "bound"],
        &["inspect", "ir", "-"],
        &["inspect", "bound", "--full", "-"],
        &["inspect", "unknown", "-"],
        &["resolve"],
        &["--check", "-"],
        &["--emit", "bound", "-"],
    ] {
        let output = run(args, b"");
        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty());
        assert!(!output.stderr.is_empty());
    }
}

#[test]
fn help_and_version_describe_the_binary() {
    let help = run(&["--help"], b"");
    assert!(help.status.success());
    let help = String::from_utf8(help.stdout).unwrap();
    for command in ["new", "init", "test", "check", "inspect", "resolve"] {
        assert!(help.contains(command));
    }
    let version = run(&["--version"], b"");
    assert!(version.status.success());
    assert_eq!(
        String::from_utf8(version.stdout).unwrap().trim(),
        concat!("arcana ", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn tokens_and_ast_use_the_same_parse() {
    let input = "城市 <= <=猫>".as_bytes();
    let output = run(&["inspect", "tokens", "-"], input);
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "0..6\tIdentifier\t\"城市\"\n7..9\tLtEq\t\"<=\"\n10..16\tSourceRef\t\"<=猫>\"\n"
    );
    let output = run(&["inspect", "ast", "-"], input);
    assert!(output.status.success());
    let tree = String::from_utf8(output.stdout).unwrap();
    assert!(tree.contains("LessEqual"));
    assert!(tree.contains("SourceRef"));
}

#[test]
fn syntax_errors_stop_token_output_after_the_offending_lookahead() {
    let input = b"[1 2, <a>]";
    let tokens = run(&["inspect", "tokens", "-"], input);
    let ast = run(&["inspect", "ast", "-"], input);
    assert!(!tokens.status.success());
    assert!(!ast.status.success());
    assert_eq!(
        tokens.stdout,
        b"0..1\tLBracket\t\"[\"\n1..2\tNumberLiteral\t\"1\"\n3..4\tNumberLiteral\t\"2\"\n"
    );
    assert!(ast.stdout.is_empty());
    assert_eq!(tokens.stderr, ast.stderr);
    assert!(
        String::from_utf8(tokens.stderr)
            .unwrap()
            .contains("<stdin>:1:4:")
    );
}

#[test]
fn closing_the_inspection_pipe_keeps_the_frontend_status() {
    let inspect = |stage: &str, file: &str| {
        let (reader, writer) = std::io::pipe().unwrap();
        drop(reader);
        support::cli(&["inspect", stage, file])
            .stdout(writer)
            .output()
            .unwrap()
    };
    for stage in ["tokens", "ast", "bound", "computation"] {
        let output = inspect(stage, "src/template/main.arc");
        assert!(output.status.success(), "{stage}: {output:?}");
        assert!(output.stderr.is_empty());
    }

    // Tokens can reach the pipe before the parser finds an error.
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("broken.arc");
    std::fs::write(&file, "[1 2]").unwrap();
    let file = file.to_str().unwrap();
    let output = inspect("tokens", file);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(output.stderr, run(&["check", file], b"").stderr);
}

#[test]
fn invalid_utf8_uses_byte_ranges_without_scanning_partial_input() {
    for (input, range) in [
        (&b"x\xff where"[..], "1..2"),
        (&b"\xef\xbb\xbfwhere \xe7\x8c"[..], "9..11"),
    ] {
        let output = run(&["inspect", "tokens", "-"], input);
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
        assert!(
            String::from_utf8(output.stderr)
                .unwrap()
                .contains(&format!("<stdin>:{range}"))
        );
    }
}

#[test]
fn lexical_errors_use_original_locations_and_stop_scanning() {
    let input = "\u{feff}[\r\n城市,\r \n !, x, !]".as_bytes();
    let output = run(&["inspect", "tokens", "-"], input);
    assert!(!output.status.success());
    assert_eq!(
        String::from_utf8(output.stderr).unwrap(),
        "<stdin>:4:2: error: lexer does not yet support '!'\n"
    );
    assert!(!String::from_utf8(output.stdout).unwrap().contains('x'));
}

#[test]
fn multiline_errors_preserve_locations_and_suppress_incomplete_tokens() {
    let input = "[// note\r\n\"\"\"\r\n  猫\\q\n  \"\"\"]".as_bytes();
    let output = run(&["inspect", "tokens", "-"], input);
    assert!(!output.status.success());
    assert_eq!(output.stdout, b"0..1\tLBracket\t\"[\"\n");
    assert_eq!(
        output.stderr,
        b"<stdin>:3:4: error: invalid string escape\n"
    );
}

#[test]
fn check_is_silent_and_does_not_load_targets_or_evaluate() {
    for input in [
        "{ answer: 42, other: <./missing.arc> }",
        "x where { x = x }",
        "if true then 42 else decipher 0",
        "é where { e\u{301} = 42 }",
    ] {
        let output = run(&["check", "-"], input.as_bytes());
        assert!(output.status.success(), "{input}: {:?}", output.stderr);
        assert!(output.stdout.is_empty());
        assert!(output.stderr.is_empty());
    }
}

#[test]
fn syntax_inspection_skips_the_static_checks_required_by_both_irs() {
    let input = "\u{feff}{\r\n  城市: bad,\n  城市: other\r\n}".as_bytes();
    for mode in ["tokens", "ast"] {
        let output = run(&["inspect", mode, "-"], input);
        assert!(output.status.success());
        assert!(!output.stdout.is_empty());
        assert!(output.stderr.is_empty());
    }

    for args in CHECKED_STAGES {
        let output = run(args, input);
        assert_eq!(output.status.code(), Some(1));
        assert!(output.stdout.is_empty());
        assert_eq!(
            String::from_utf8(output.stderr).unwrap(),
            "<stdin>:2:7: error: unbound name 'bad'\n\
             <stdin>:3:3: error: duplicate field '城市'\n\
             <stdin>:2:3: note: first field '城市' is here\n\
             <stdin>:3:7: error: unbound name 'other'\n"
        );
    }
}

#[test]
fn earlier_frontend_errors_prevent_semantic_output() {
    for input in [&b"[unknown, 1 + ]"[..], b"[unknown, !]", b"x\xff"] {
        let syntax = run(&["inspect", "ast", "-"], input);
        assert_eq!(syntax.status.code(), Some(1));
        assert!(!String::from_utf8_lossy(&syntax.stderr).contains("unbound"));
        for args in CHECKED_STAGES {
            let output = run(args, input);
            assert_eq!(output.status.code(), Some(1));
            assert_eq!(output.stderr, syntax.stderr);
            assert!(output.stdout.is_empty());
        }
    }
}

#[test]
fn computation_inspection_distinguishes_origins_from_selected_operations() {
    let args = ["inspect", "computation", "-"];
    let input = b"if true then [if true then 007 else null] else <./missing>";
    let output = run(&args, input);
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "root c0 origin 0..58\n\
         c0\t13..41\treturn List [delay c1 origin 14..40 []]\n\
         c1\t27..30\treturn Integer(\"007\")\n"
    );

    let invalid = run(&args, b"if true then 007 else x");
    assert!(!invalid.status.success());
    assert!(invalid.stdout.is_empty());
    assert_eq!(invalid.stderr, b"<stdin>:1:23: error: unbound name 'x'\n");
}

#[test]
fn bound_output_connects_each_reference_with_its_binding() {
    let input = b"x where { x = 1 }";
    let output = run(&["inspect", "bound", "-"], input);
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "root e2\n\
         b0\t10..11\t\"x\" Definition { value: e1 }\n\
         e0\t0..1\tReference(b0)\n\
         e1\t14..15\tInteger(\"1\")\n\
         e2\t0..17\tWhere { body: e0, definitions: [b0] }\n"
    );
}

#[test]
fn both_irs_preserve_decimal_and_reference_spellings_without_loading_targets() {
    let input = "[000, <\r\n猫>, <>]".as_bytes();
    let output = run(&["inspect", "bound", "-"], input);
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "root e3\n\
         e0\t1..4\tInteger(\"000\")\n\
         e1\t6..13\tSourceRef { content: \"\\r\\n猫\", content_range: 7..12 }\n\
         e2\t15..17\tSourceRef { content: \"\", content_range: 16..16 }\n\
         e3\t0..18\tList([e0, e1, e2])\n"
    );
    let output = run(&["inspect", "computation", "-"], input);
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "root c0\n\
         c0\t0..18\treturn List [delay c1 [], delay c2 [], delay c3 []]\n\
         c1\t1..4\treturn Integer(\"000\")\n\
         c2\t6..13\tload \"\\r\\n猫\" 7..12\n\
         c3\t15..17\tload \"\" 16..16\n"
    );
}

#[test]
fn computation_output_shows_what_each_delay_and_continuation_keeps() {
    let input = b"f(x) where { x = 000, f = |a| [a, arcanum x] }";
    let output = run(&["inspect", "computation", "-"], input);
    assert!(output.status.success());
    assert!(output.stderr.is_empty());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "root c0\n\
         c0\t0..46\tletrec {l0 = c2 [], l1 = c3 [l0]} in c1 [l1, l0]\n\
         c1\t0..4\teval c4 save [l0] then Apply [reuse l0]\n\
         c2\t17..20\treturn Integer(\"000\")\n\
         c3\t26..44\treturn Function [l2] -> c5 [l0]\n\
         c4\t0..1\tforce l1\n\
         c5\t30..44\treturn List [reuse l2, delay c6 [l0]]\n\
         c6\t34..43\treturn Arcanum reuse l0\n"
    );
}

#[test]
fn nested_continuations_show_locals_for_each_pending_operation() {
    let input = b"|p, f, g, x, y| (if p then f else g)(x, y, x + y)";
    let output = run(&["inspect", "computation", "-"], input);
    assert!(output.status.success());
    let code = String::from_utf8(output.stdout).unwrap();
    assert!(code.contains("save [l1, l2] then Branch"));
    assert!(code.contains("save [l3, l4] then Apply [reuse l3, reuse l4, delay c3 [l3, l4]]"));
    assert!(code.contains("save [l4] then Arithmetic"));
}

#[test]
fn inspection_summarizes_wide_capture_plans_unless_explicitly_expanded() {
    for width in [32, 33] {
        let names = (0..width)
            .map(|i| format!("x{i}"))
            .collect::<Vec<_>>()
            .join(",");
        // Three closures, a waiting call and its delayed argument all
        // need the same set. The parameter list must stay visible.
        let input = format!("|{names}| || || || x0([{names}])");
        let inspect = |args: &[&str]| {
            let output = run(args, input.as_bytes());
            assert!(output.status.success(), "{output:?}");
            assert!(output.stderr.is_empty());
            String::from_utf8(output.stdout).unwrap()
        };
        let compact = inspect(&["inspect", "computation", "-"]);
        let full = inspect(&["inspect", "computation", "--full", "-"]);
        if width == 32 {
            assert_eq!(compact, full);
        } else {
            assert_eq!(compact.matches("[33 locals]").count(), 5);
            assert!(compact.contains("save [33 locals]"));
            assert!(!full.contains("[33 locals]"));
            // The last local appears in the parameter and operand lists,
            // plus all five capture plans in the expanded output.
            assert_eq!(compact.matches("l32").count(), 2);
            assert_eq!(full.matches("l32").count(), 7);
        }
    }
}

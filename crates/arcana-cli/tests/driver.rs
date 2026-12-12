use std::io::Write;
use std::process::{Command, Output, Stdio};

fn run(args: &[&str], bytes: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_arcana"))
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(bytes).unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn emit_is_required() {
    let output = Command::new(env!("CARGO_BIN_EXE_arcana"))
        .arg("-")
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8(output.stderr).unwrap().contains("--emit"));
}

#[test]
fn tokens_and_ast_use_the_same_parse() {
    let input = "城市 <= <=猫>".as_bytes();
    let output = run(&["-", "--emit", "tokens"], input);
    assert!(output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "0..6\tIdentifier\t\"城市\"\n7..9\tLtEq\t\"<=\"\n10..16\tSourceRef\t\"<=猫>\"\n"
    );
    let output = run(&["--emit", "ast", "-"], input);
    assert!(output.status.success());
    let tree = String::from_utf8(output.stdout).unwrap();
    assert!(tree.contains("LessEqual"));
    assert!(tree.contains("SourceRef"));
}

#[test]
fn syntax_errors_stop_token_output_after_the_offending_lookahead() {
    let input = b"[1 2, <a>]";
    let tokens = run(&["--emit", "tokens", "-"], input);
    let ast = run(&["--emit", "ast", "-"], input);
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
fn invalid_utf8_uses_byte_ranges_without_scanning_partial_input() {
    for (input, range) in [
        (&b"x\xff where"[..], "1..2"),
        (&b"\xef\xbb\xbfwhere \xe7\x8c"[..], "9..11"),
    ] {
        let output = run(&["--emit", "tokens", "-"], input);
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
    let output = run(&["--emit", "tokens", "-"], input);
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
    let output = run(&["--emit", "tokens", "-"], input);
    assert!(!output.status.success());
    assert_eq!(output.stdout, b"0..1\tLBracket\t\"[\"\n");
    assert_eq!(
        output.stderr,
        b"<stdin>:3:4: error: invalid string escape\n"
    );
}

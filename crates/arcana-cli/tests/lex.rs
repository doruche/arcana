use std::io::Write;
use std::process::{Command, Output, Stdio};

fn lex_stdin(bytes: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_arcana"))
        .args(["lex", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child.stdin.take().unwrap().write_all(bytes).unwrap();
    child.wait_with_output().unwrap()
}

#[test]
fn tokens_after_an_error_still_reach_stdout() {
    let output = lex_stdin("城市 ! x".as_bytes());
    assert!(!output.status.success());
    assert_eq!(
        String::from_utf8(output.stdout).unwrap(),
        "0..6\tIdentifier\t\"城市\"\n9..10\tIdentifier\t\"x\"\n"
    );
    let diagnostic = String::from_utf8(output.stderr).unwrap();
    assert!(diagnostic.contains("<stdin>:1:4:"));
    assert!(diagnostic.contains("lexer does not yet support '!'"));
}

#[test]
fn invalid_utf8_uses_byte_ranges_without_scanning_partial_input() {
    for (input, range) in [
        (&b"x\xff where"[..], "1..2"),
        (&b"\xef\xbb\xbfwhere \xe7\x8c"[..], "9..11"),
    ] {
        let output = lex_stdin(input);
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
fn reports_each_location_across_a_bom_and_mixed_line_endings() {
    let output = lex_stdin("\u{feff}!\r\n城市\t!\rx\n!".as_bytes());
    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).unwrap();
    let locations: Vec<_> = stderr
        .lines()
        .map(|line| line.split_once(": error: ").unwrap().0)
        .collect();
    assert_eq!(locations, ["<stdin>:1:1", "<stdin>:2:4", "<stdin>:4:1"]);
}

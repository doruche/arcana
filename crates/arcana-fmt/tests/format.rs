use std::mem::discriminant;

use arcana_fmt::{FormatOptions, format};
use arcana_parser::Parser;
use arcana_source::SourceText;
use arcana_syntax::ast::{Ast, Event};
use arcana_syntax::{Lexeme, TokenKind};

fn parse(source: &SourceText) -> (Ast, Vec<&str>) {
    let mut spellings = Vec::new();
    let ast = Parser::new(source)
        .on_lexeme(|event| match event {
            Lexeme::Token(token) if token.kind() != TokenKind::Comma => {
                spellings.push(token.text())
            },
            Lexeme::LineComment { text, .. } => spellings.push(text),
            _ => {},
        })
        .parse()
        .unwrap();
    (ast, spellings)
}

// Compare the exact spellings and grouping independently of source ranges.
// Enter and exit events distinguish siblings from nested expressions.
fn checked(input: &str, options: FormatOptions) -> String {
    let source = SourceText::new(input);
    let output = format(&source, &options).unwrap();
    let formatted = SourceText::new(&output);
    assert_eq!(format(&formatted, &options).unwrap(), output, "{input}");
    let (before, original) = parse(&source);
    let (after, rewritten) = parse(&formatted);
    assert_eq!(original, rewritten);
    let shape = |event| {
        let (Event::Enter(expr) | Event::Exit(expr)) = event;
        (discriminant(&event), discriminant(&expr.kind()))
    };
    assert!(
        before.walk().map(shape).eq(after.walk().map(shape)),
        "{input}"
    );
    output
}

fn narrow(width: u16) -> FormatOptions {
    FormatOptions {
        line_width: width.try_into().unwrap(),
        indent_width: 2.try_into().unwrap(),
    }
}

#[test]
fn punctuation_grouping_and_raw_spelling_survive_formatting() {
    let input = "\u{feff} {e\u{301}: ( - 007+2)*3,x: \"\\u{4E00}\",ref:a<=< // >,z:f( ) .x[ 0 ]}";
    assert_eq!(
        checked(input, FormatOptions::default()),
        "\u{feff}{ e\u{301}: (-007 + 2) * 3, x: \"\\u{4E00}\", ref: a <= < // >, z: f().x[0] }\n"
    );
    let literal = "\"\"\"\n\t  inside // text\r\n\t\"\"\"";
    let reference = "< path // a\nb >";
    for eol in ["\r\n", "\r", "\n"] {
        assert_eq!(
            checked(
                &format!("[{literal},{reference}]{eol}"),
                FormatOptions::default()
            ),
            format!("[{eol}    {literal},{eol}    {reference},{eol}]{eol}")
        );
    }
}

#[test]
fn a_zero_width_identifier_still_starts_the_line() {
    assert_eq!(
        checked("\u{1160}.foo", FormatOptions::default()),
        "\u{1160}.foo\n"
    );
    assert_eq!(checked("\u{1160}+f(1)", narrow(7)), "\u{1160} + f(1)\n");
}

#[test]
fn trailing_commas_blank_groups_and_display_columns_control_breaks() {
    assert_eq!(checked("[城市,海,港口]", narrow(16)), "[城市, 海, 港口]\n");
    assert_eq!(
        checked("[城市,海,港口]", narrow(15)),
        "[\n  城市,\n  海,\n  港口,\n]\n"
    );
    assert_eq!(checked("f(g(x,y,))", narrow(80)), "f(g(\n  x,\n  y,\n))\n");
    assert_eq!(
        checked("a where{x=1,\n\n\n y=2}", narrow(80)),
        "a where {\n  x = 1,\n\n  y = 2,\n}\n"
    );
    assert_eq!(
        checked(
            "|x,y|if x then alpha else if y then beta else gamma where{z=1}",
            narrow(27)
        ),
        "|x, y|\n  if x then alpha\n  else if y then beta\n  else gamma\nwhere { z = 1 }\n"
    );
}

#[test]
fn comments_stay_with_their_members_and_inside_empty_delimiters() {
    let input = "// header\n{x:1 // first\n,\n\n// second\ny: // here\n{\n// empty\n}} // end  ";
    let expected = "// header\n{\n  x: 1, // first\n\n  // second\n  y: // here\n    {\n      // empty\n    },\n} // end  \n";
    assert_eq!(checked(input, narrow(80)), expected);
}

#[test]
fn any_token_boundary_can_hold_comments() {
    let source = SourceText::new(
        "if not p or q and r then (|x,y| arcanum {id:x,items:[y]})(t,-1).items[0] \
         else decipher <//> where {p=a<=<=>,q=f(),r=|| null}",
    );
    let mut offsets = vec![0];
    Parser::new(&source)
        .on_token(|token| offsets.push(token.range().end))
        .parse()
        .unwrap();
    for offset in offsets {
        let (before, after) = source.as_str().split_at(offset);
        for width in [1, 36, 100] {
            checked(
                &format!("{before} // trailing\r\n// own line\n{after}"),
                narrow(width),
            );
        }
    }
}

#[test]
fn syntax_errors_retain_the_original_diagnostic() {
    for input in [
        "",
        "// only",
        "x where {",
        "r.<foo>",
        "a < b <= c",
        "[\"unterminated",
    ] {
        let source = SourceText::new(input);
        let error = Parser::new(&source).parse().unwrap_err();
        assert_eq!(format(&source, &FormatOptions::default()), Err(error));
    }
}

#[test]
fn deep_and_wide_inputs_do_not_require_recursive_layout_or_unbounded_indentation() {
    let n = 10_000;
    let nested = format!("{}x{}", "f([".repeat(n), "])".repeat(n));
    let output = checked(&nested, narrow(24));
    assert!(output.len() < n * 120);
    let forced = format!("{}x{}", "[".repeat(500), ",]".repeat(500));
    let output = checked(
        &forced,
        FormatOptions {
            line_width: std::num::NonZeroU16::MAX,
            indent_width: std::num::NonZeroU8::MAX,
        },
    );
    assert!(
        output
            .lines()
            .all(|line| line.len() - line.trim_start().len() <= 256)
    );
    let wide = format!("[{}y]", "x,".repeat(n));
    assert_eq!(checked(&wide, narrow(24)).lines().count(), n + 3);
    checked(&format!("{}x", "x+".repeat(n)), narrow(24));
}

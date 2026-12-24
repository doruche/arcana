use arcana_parser::Parser;
use arcana_source::SourceText;
use arcana_syntax::TokenKind::*;
use arcana_syntax::ast::ExprKind;

#[test]
fn lookahead_emits_each_complete_token_once() {
    let source = SourceText::new("\u{feff}f([<=猫>], a+b<=<>, x<<!\n/>)");
    let mut tokens = Vec::new();
    let ast = Parser::new(&source)
        .on_token(|token| tokens.push((token.kind(), token.text())))
        .parse()
        .unwrap();
    let plain = Parser::new(&source).parse().unwrap();
    for tree in [&ast, &plain] {
        let ExprKind::Call { callee, arguments } = tree.root().kind() else {
            panic!()
        };
        assert_eq!(callee.text(), "f");
        assert!(
            arguments
                .map(|arg| arg.text())
                .eq(["[<=猫>]", "a+b<=<>", "x<<!\n/>"])
        );
    }
    assert_eq!(
        tokens,
        [
            (Identifier, "f"),
            (LParen, "("),
            (LBracket, "["),
            (SourceRef, "<=猫>"),
            (RBracket, "]"),
            (Comma, ","),
            (Identifier, "a"),
            (Plus, "+"),
            (Identifier, "b"),
            (LtEq, "<="),
            (SourceRef, "<>"),
            (Comma, ","),
            (Identifier, "x"),
            (Lt, "<"),
            (SourceRef, "<!\n/>"),
            (RParen, ")"),
        ]
    );
}

#[test]
fn failed_parses_expose_only_complete_tokens_through_first_error() {
    for (input, range, expected) in [
        ("r.<oops", 2..3, vec![Identifier, Dot]),
        ("{ <x>: 1 }", 2..3, vec![LBrace]),
        ("[<oops", 1..6, vec![LBracket]),
        ("a < b <= c", 6..8, vec![Identifier, Lt, Identifier, LtEq]),
        (
            "[1 2, <a>]",
            3..4,
            vec![LBracket, NumberLiteral, NumberLiteral],
        ),
        ("x <", 3..3, vec![Identifier, Lt]),
    ] {
        let source = SourceText::new(input);
        let mut tokens = Vec::new();
        let err = Parser::new(&source)
            .on_token(|token| tokens.push(token.kind()))
            .parse()
            .unwrap_err();
        assert_eq!(err.range, range, "{input}");
        assert_eq!(tokens, expected, "{input}");
        assert_eq!(err, Parser::new(&source).parse().unwrap_err());
    }
}

#[test]
fn comments_separate_tokens_but_preserve_literal_and_reference_contents() {
    let literal = "\"\"\"\n\t猫//\\u{21}\r\n\t\"\"\"";
    let input = format!("[{literal}, <https://a> // comment\n] /// end");
    let source = SourceText::new(&input);
    let mut tokens = Vec::new();
    let ast = Parser::new(&source)
        .on_token(|token| tokens.push((token.kind(), token.text())))
        .parse()
        .unwrap();
    assert_eq!(ast.root().range(), 0..input.find(']').unwrap() + 1);
    assert_eq!(
        tokens,
        [
            (LBracket, "["),
            (StringLiteral, literal),
            (Comma, ","),
            (SourceRef, "<https://a>"),
            (RBracket, "]"),
        ]
    );
}

#[test]
fn token_views_can_outlive_the_parser_and_its_lookahead() {
    let source = SourceText::new("\u{feff}城市 // trailing comment");
    let mut tokens = Vec::new();
    Parser::new(&source)
        .on_token(|token| tokens.push(token))
        .parse()
        .unwrap();
    let [token] = tokens[..] else { panic!() };
    assert_eq!(token.kind(), Identifier);
    assert_eq!(token.range(), 3..9);
    assert_eq!(token.text(), "城市");
    assert!(std::ptr::eq(token.text(), &source.as_str()[3..9]));
}

#[test]
fn conformance_literal_positions_are_original_byte_offsets() {
    for (input, expected) in [
        (
            r#"{ 城市: "杭州", 人口: 42 }"#,
            vec![(StringLiteral, 10..18), (NumberLiteral, 28..30)],
        ),
        ("-00042", vec![(Minus, 0..1), (NumberLiteral, 1..6)]),
        ("184467440737095516160", vec![(NumberLiteral, 0..21)]),
    ] {
        let source = SourceText::new(input);
        let mut actual = Vec::new();
        Parser::new(&source)
            .on_token(|token| {
                if matches!(token.kind(), StringLiteral | NumberLiteral | Minus) {
                    actual.push((token.kind(), token.range()));
                }
            })
            .parse()
            .unwrap();
        assert_eq!(actual, expected);
    }
}

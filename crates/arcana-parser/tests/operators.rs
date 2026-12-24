use arcana_parser::Parser;
use arcana_source::SourceText;
use arcana_syntax::BinaryOp;
use arcana_syntax::ast::ExprKind;

#[test]
fn every_pair_of_binary_operators_follows_the_grammar_table() {
    use BinaryOp::*;
    // Tightest first, independently of the parser's numeric powers.
    let operators = [
        ("*", Multiply, 0),
        ("/", Divide, 0),
        ("%", Remainder, 0),
        ("+", Add, 1),
        ("-", Subtract, 1),
        ("<", Less, 2),
        ("<=", LessEqual, 2),
        (">", Greater, 2),
        (">=", GreaterEqual, 2),
        ("==", Equal, 3),
        ("!=", NotEqual, 3),
        ("and", And, 4),
        ("or", Or, 5),
    ];
    for (a, op_a, i) in operators {
        for (b, op_b, j) in operators {
            let input = format!("x {a} y {b} z");
            let source = SourceText::new(&input);
            let result = Parser::new(&source).parse();
            if i == j && matches!(i, 2 | 3) {
                let start = input.rfind(b).unwrap();
                assert_eq!(result.unwrap_err().range, start..start + b.len(), "{input}");
                continue;
            }
            let ast = result.unwrap();
            let ExprKind::Binary { op, left, right } = ast.root().kind() else {
                panic!("{input}")
            };
            let actual = (op, left.text(), right.text());
            if i <= j {
                assert_eq!(actual, (op_b, format!("x {a} y").as_str(), "z"), "{input}");
            } else {
                assert_eq!(actual, (op_a, "x", format!("y {b} z").as_str()), "{input}");
            }
        }
    }
}

#[test]
fn prefix_operators_admit_postfix_chains_and_not_extends_through_equality() {
    for input in [
        "arcanum f(x).a[0] + y",
        "decipher f(x).a[0] * y",
        "-f(x).a[0] / y",
    ] {
        let source = SourceText::new(input);
        let ast = Parser::new(&source).parse().unwrap();
        let ExprKind::Binary { left, .. } = ast.root().kind() else {
            panic!()
        };
        let ExprKind::Prefix { operand, .. } = left.kind() else {
            panic!()
        };
        assert_eq!(operand.text(), "f(x).a[0]");
    }
    let source = SourceText::new("not a < b == c and d");
    let ast = Parser::new(&source).parse().unwrap();
    let ExprKind::Binary { left, .. } = ast.root().kind() else {
        panic!()
    };
    let ExprKind::Prefix { operand, .. } = left.kind() else {
        panic!()
    };
    assert_eq!(operand.text(), "a < b == c");
}

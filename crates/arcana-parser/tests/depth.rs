use arcana_parser::Parser;
use arcana_source::SourceText;
use arcana_syntax::BinaryOp;
use arcana_syntax::ast::ExprKind;

#[test]
fn long_left_associative_chains_drop_safely_on_success_and_error() {
    let count = 25_000;
    let mut input = "1+".repeat(count);
    let end = input.len();
    let error = Parser::new(&SourceText::new(&input)).parse().unwrap_err();
    assert_eq!(error.range, end..end);

    input.push('1');
    let source = SourceText::new(&input);
    let ast = Parser::new(&source).parse().unwrap();
    let mut expr = ast.root();
    for _ in 0..count {
        let ExprKind::Binary {
            op: BinaryOp::Add,
            left,
            right,
        } = expr.kind()
        else {
            panic!()
        };
        assert_eq!(right.text(), "1");
        expr = left;
    }
    assert_eq!(expr.text(), "1");
}

#[test]
fn nested_frames_accept_deep_input_and_report_missing_delimiters_at_eof() {
    let count = 4_000;
    let input = format!("{}true{}", "(not [".repeat(count), ",])".repeat(count));
    let source = SourceText::new(&input);
    let ast = Parser::new(&source).parse().unwrap();
    let mut expr = ast.root();
    for _ in 0..count {
        let ExprKind::Group(inner) = expr.kind() else {
            panic!()
        };
        let ExprKind::Prefix { operand, .. } = inner.kind() else {
            panic!()
        };
        let ExprKind::List(mut elements) = operand.kind() else {
            panic!()
        };
        assert_eq!(elements.len(), 1);
        expr = elements.next().unwrap();
    }
    assert!(matches!(expr.kind(), ExprKind::Boolean(true)));

    let end = input.len() - 1;
    let source = SourceText::new(&input[..end]);
    let error = Parser::new(&source).parse().unwrap_err();
    assert_eq!(error.range, end..end);
    assert_eq!(error.message, "expected ')'");
}

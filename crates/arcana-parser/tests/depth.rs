use arcana_parser::Parser;
use arcana_source::SourceText;
use arcana_syntax::ast::{BinaryOp, ExprKind};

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

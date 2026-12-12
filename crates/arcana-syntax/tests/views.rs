use arcana_source::SourceText;
use arcana_syntax::ast::{Ast, ExprKind, storage};

#[test]
fn the_same_ranges_in_distinct_trees_read_their_own_source() {
    let number = storage::Expr {
        kind: storage::ExprKind::Number,
        range: 0..2,
    };
    let first = SourceText::new("01");
    let second = SourceText::new("42");
    let a = Ast::from_storage(&first, number.clone());
    let b = Ast::from_storage(&second, number);
    assert_eq!(a.root().range(), b.root().range());
    assert_eq!(a.root().text(), "01");
    assert_eq!(b.root().text(), "42");
}

#[test]
fn independent_traversals_borrow_the_same_nodes_and_spellings() {
    let source = SourceText::new("[01, 2]");
    let root = storage::Expr {
        kind: storage::ExprKind::List(vec![
            storage::Expr {
                kind: storage::ExprKind::Number,
                range: 1..3,
            },
            storage::Expr {
                kind: storage::ExprKind::Number,
                range: 5..6,
            },
        ]),
        range: 0..7,
    };
    let ast = Ast::from_storage(&source, root);
    let ExprKind::List(mut first) = ast.root().kind() else {
        panic!()
    };
    let one = first.next().unwrap();
    assert!(matches!(one.kind(), ExprKind::Number));
    assert_eq!(first.len(), 1);
    let ExprKind::List(mut second) = ast.root().kind() else {
        panic!()
    };
    assert_eq!(second.len(), 2);
    assert!(std::ptr::eq(one.text(), second.next().unwrap().text()));
    assert_eq!(first.next().unwrap().text(), "2");
    assert_eq!(first.len(), 0);
}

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
    let mut first_tree = storage::Tree::default();
    let mut second_tree = storage::Tree::default();
    let first_root = first_tree.push(number.clone());
    let second_root = second_tree.push(number);
    let a = Ast::from_storage(&first, first_tree, first_root);
    let b = Ast::from_storage(&second, second_tree, second_root);
    assert_eq!(a.root().range(), b.root().range());
    assert_eq!(a.root().text(), "01");
    assert_eq!(b.root().text(), "42");
}

#[test]
fn independent_traversals_borrow_the_same_nodes_and_spellings() {
    let ast = pair(&SourceText::new("[1, 2]"));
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

fn pair(source: &SourceText) -> Ast {
    let mut tree = storage::Tree::default();
    let items = [1..2, 4..5].map(|range| {
        tree.push(storage::Expr {
            kind: storage::ExprKind::Number,
            range,
        })
    });
    let root = tree.push(storage::Expr {
        kind: storage::ExprKind::List(items.into()),
        range: 0..6,
    });
    Ast::from_storage(source, tree, root)
}

#[test]
fn maps_distinguish_occurrences_and_recognize_fresh_views() {
    let ast = pair(&SourceText::new("[1, 1]"));
    let mut map = ast.expr_map(0);
    let ExprKind::List(items) = ast.root().kind() else {
        panic!()
    };
    for (index, item) in items.enumerate() {
        map[item] = index + 1;
    }
    let ExprKind::List(items) = ast.root().kind() else {
        panic!()
    };
    assert!(items.map(|expr| map[expr]).eq([1, 2]));
    assert_eq!(map[ast.root()], 0);
}

#[test]
#[should_panic(expected = "expression belongs to another AST")]
fn a_map_rejects_a_matching_position_in_a_different_tree() {
    let source = SourceText::new("[1, 1]");
    let a = pair(&source);
    let b = pair(&source);
    let mut results = a.expr_map(None);
    results[b.root()] = Some(1);
}

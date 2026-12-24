use arcana_source::SourceText;
use arcana_syntax::ast::Ast;
use arcana_syntax::ast::storage::{Expr, ExprKind, Tree};

#[test]
#[should_panic(expected = "syntax child must precede its parent")]
fn an_id_from_another_tree_cannot_create_a_self_cycle() {
    let other = Tree::default().push(Expr {
        kind: ExprKind::Number,
        range: 1..2,
    });
    let mut tree = Tree::default();
    let root = tree.push(Expr {
        kind: ExprKind::Group(other),
        range: 0..3,
    });
    Ast::from_storage(&SourceText::new("(1)"), tree, root);
}

#[test]
#[should_panic(expected = "syntax node used more than once")]
fn equal_spellings_must_have_distinct_occurrences() {
    let mut tree = Tree::default();
    let number = tree.push(Expr {
        kind: ExprKind::Number,
        range: 1..2,
    });
    let root = tree.push(Expr {
        kind: ExprKind::List(vec![number, number]),
        range: 0..5,
    });
    Ast::from_storage(&SourceText::new("[1,1]"), tree, root);
}

#[test]
#[should_panic(expected = "invalid name range")]
fn names_must_be_on_utf8_boundaries() {
    let mut tree = Tree::default();
    let body = tree.push(Expr {
        kind: ExprKind::Null,
        range: 6..10,
    });
    let partial_name = 1..3;
    let root = tree.push(Expr {
        kind: ExprKind::Lambda {
            parameters: vec![partial_name],
            body,
        },
        range: 0..10,
    });
    Ast::from_storage(&SourceText::new("|猫| null"), tree, root);
}

#[test]
#[should_panic(expected = "syntax parts must follow source order")]
fn a_selector_cannot_precede_its_record() {
    let mut tree = Tree::default();
    let record = tree.push(Expr {
        kind: ExprKind::Identifier,
        range: 2..3,
    });
    let root = tree.push(Expr {
        kind: ExprKind::FieldAccess { record, name: 0..1 },
        range: 0..3,
    });
    Ast::from_storage(&SourceText::new("x.y"), tree, root);
}

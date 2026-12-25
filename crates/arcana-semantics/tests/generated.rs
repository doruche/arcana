use std::collections::HashSet;

use arcana_ir::{Captures, ExprKind};
use arcana_parser::Parser;
use arcana_semantics::analyze;
use arcana_source::{SourceText, TextRange};
use arcana_syntax::TokenKind;
use arcana_syntax::ast::{Event, ExprKind as Syntax};

const READS: &str = "[x, y, é, e\u{301}]";

// Nest an expression in a lambda, a call argument, a where body or either
// definition. Read names again in siblings after leaving the inner scope.
fn contexts(inner: &str) -> [String; 6] {
    [
        format!("(|x| {inner})(x)"),
        format!("(|e\u{301}, y| {inner})(é, y)"),
        format!("(|x, y| {READS})({inner}, {READS})"),
        format!("({inner} where {{ x = {READS}, y = {READS} }})"),
        format!("({READS} where {{ é = {inner}, x = {READS} }})"),
        format!("({READS} where {{ y = {READS}, e\u{301} = {inner} }})"),
    ]
}

#[test]
fn every_reference_targets_the_smallest_enclosing_scope_with_its_name() {
    for a in contexts(READS) {
        for b in contexts(&a) {
            for c in contexts(&b) {
                check(&format!("|x, y, é| [{c}, {READS}]"));
            }
        }
    }
}

fn check(input: &str) {
    let source = SourceText::new(input);
    // Every identifier in this grammar is either a declaration or a reference.
    let mut identifiers = HashSet::new();
    let ast = Parser::new(&source)
        .on_token(|token| {
            if token.kind() == TokenKind::Identifier {
                identifiers.insert(token.range());
            }
        })
        .parse()
        .unwrap();

    // Compare source intervals independently of traversal and allocation order.
    let mut declarations = Vec::new();
    for event in ast.walk() {
        let Event::Enter(expr) = event else { continue };
        match expr.kind() {
            Syntax::Lambda { parameters, .. } => {
                declarations.extend(parameters.map(|p| (expr.range(), p.range())));
            },
            Syntax::Where { definitions, .. } => {
                declarations.extend(definitions.map(|d| (expr.range(), d.name().range())));
            },
            _ => {},
        }
    }

    for (_, name) in &declarations {
        assert!(identifiers.remove(name), "{input} at {name:?}");
    }

    // The grammar uses only one pair of canonically equivalent spellings.
    let key = |range: &TextRange| match &input[range.clone()] {
        "e\u{301}" => "é",
        other => other,
    };
    let unit = analyze(&ast).unwrap_or_else(|errors| panic!("{input}: {errors:?}"));
    assert_eq!(unit.bindings().len(), declarations.len(), "{input}");
    let mut uses = Vec::new();
    for (_, expr) in unit.expressions() {
        let ExprKind::Reference(id) = expr.kind else {
            continue;
        };
        let usage = &expr.range;
        assert!(identifiers.remove(usage), "{input} at {usage:?}");
        let name = key(usage);
        let (scope, expected) = declarations
            .iter()
            .filter(|(scope, decl)| scope.contains(&usage.start) && key(decl) == name)
            .min_by_key(|(scope, _)| scope.len())
            .unwrap();
        let location = unit.binding_position(id);
        let owner = &unit[location.owner];
        assert_eq!(&owner.range, scope);
        let bindings = match &owner.kind {
            ExprKind::Lambda { parameters, .. } => parameters,
            ExprKind::Where { definitions, .. } => definitions,
            _ => panic!("unexpected declaration site"),
        };
        assert_eq!(bindings[location.index], id);
        uses.push((usage.start, expected.start));
        let binding = &unit[id].name;
        assert_eq!(&*binding.normalized, name, "{input} at {usage:?}");
        assert_eq!(&binding.range, expected, "{input} at {usage:?}");
    }
    for (id, expr) in unit.expressions() {
        // A free reference has a use inside the expression and a
        // declaration outside it.
        let free: HashSet<_> = uses
            .iter()
            .filter_map(|(usage, declaration)| {
                (expr.range.contains(usage) && !expr.range.contains(declaration))
                    .then_some(*declaration)
            })
            .collect();
        let expected = match free.len() {
            0 => Captures::None,
            1 => {
                let (id, _) = unit
                    .bindings()
                    .find(|(_, b)| free.contains(&b.name.range.start))
                    .unwrap();
                Captures::One(id)
            },
            _ => Captures::Multiple,
        };
        assert_eq!(unit.captures(id), expected, "{input} at {:?}", expr.range);
    }
    assert!(identifiers.is_empty(), "{input} missing {identifiers:?}");
}

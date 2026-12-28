use std::collections::HashMap;

use arcana_bound::ExprKind;
use arcana_computation::{Action, CapturePlan, Continuation, Form, Operand, lower};
use arcana_parser::Parser;
use arcana_semantics::analyze;
use arcana_source::{SourceText, TextRange};

// Place the same reads on either side of a suspension or a new scope.
fn contexts(inner: &str) -> [String; 13] {
    [
        format!("(|x, é| || {inner})(x, y)"),
        format!("({inner} where {{ x = y, y = x }})"),
        format!("(x where {{ x = {inner}, y = x }})"),
        format!("(y where {{ x = y, é = {inner} }})"),
        format!("(if z then {inner} else [x, y])"),
        format!("(if {inner} then x else || y)"),
        format!("(if true then {inner} else (x where {{ x = y }}))"),
        format!("(if false then {inner} else z)"),
        format!("({inner})(x, y, x)"),
        format!("z(x, {inner}, || y)"),
        format!("(arcanum {{ x: {inner}, y: || x }})"),
        format!("(not z and ({inner} + x == y[z]))"),
        format!("((decipher z).x() < -({inner}))"),
    ]
}

#[test]
fn each_projection_keeps_exactly_the_free_locals_of_the_remaining_code() {
    for reads in ["0", "x", "[x, y, x, é, e\u{301}, z]"] {
        for inner in contexts(reads) {
            for outer in contexts(&inner) {
                check(&format!("|x, y, é, z| [x, {outer}, x]"));
            }
        }
    }
}

fn check(input: &str) {
    let ast = Parser::new(&SourceText::new(input)).parse().unwrap();
    let bound = analyze(&ast).unwrap();
    let unit = lower(&bound);
    assert!(unit.root().captures.is_empty());

    // Exclude declarations and reads inside the discarded source spans
    // independently of traversal order and code numbering.
    let discarded: Vec<_> = bound
        .expressions()
        .filter_map(|(_, expr)| {
            let ExprKind::If {
                condition,
                consequent,
                alternative,
            } = expr.kind
            else {
                return None;
            };
            match bound[condition].kind {
                ExprKind::Boolean(true) => Some(&bound[alternative].range),
                ExprKind::Boolean(false) => Some(&bound[consequent].range),
                _ => None,
            }
        })
        .collect();
    let retained = |range: &TextRange| {
        !discarded
            .iter()
            .any(|skip| skip.start <= range.start && range.end <= skip.end)
    };

    // Match declarations by enclosing expression and position, independent
    // of local numbering and of shadowing by another declaration.
    let mut declarations = HashMap::new();
    for (id, binding) in bound.bindings() {
        let position = bound.binding_position(id);
        let range = &bound[position.owner].range;
        if !retained(range) {
            continue;
        }
        let (_, owner) = unit
            .entries()
            .find(|(_, c)| &unit[c.site].range == range)
            .unwrap();
        let local = match &owner.action {
            Action::Return(Form::Function(lambda)) => lambda.parameters[position.index],
            Action::LetRec { definitions, .. } => definitions[position.index].0,
            _ => panic!("missing scope at {range:?}"),
        };
        assert!(
            declarations
                .insert(local, binding.name.range.start)
                .is_none()
        );
    }

    let verify = |capture: CapturePlan, range: TextRange| {
        // A free reference has its use inside and its declaration outside.
        let mut expected = Vec::new();
        for (_, expr) in bound.expressions() {
            if let ExprKind::Reference(id) = expr.kind {
                let declaration = bound[id].name.range.start;
                if retained(&expr.range)
                    && range.contains(&expr.range.start)
                    && !range.contains(&declaration)
                {
                    expected.push(declaration);
                }
            }
        }
        expected.sort_unstable();
        expected.dedup();
        assert_eq!(capture.len(), expected.len(), "{input} at {range:?}");
        assert_eq!(unit.captures(capture).len(), expected.len());
        // Only the expected list drops duplicates. A repeated capture is a bug.
        let mut actual: Vec<_> = unit.captures(capture).map(|l| declarations[&l]).collect();
        actual.sort_unstable();
        assert_eq!(actual, expected, "{input} at {range:?}");
        expected.len()
    };
    let operand = |op: &Operand| match op {
        Operand::Reuse(_) => 0,
        Operand::Delay(t) => verify(t.captures, unit[unit[t.code].site].range.clone()),
    };
    for (_, code) in unit.entries() {
        assert!(retained(&unit[code.site].range));
        let count = match &code.action {
            // Include parameter declarations when finding a closure's free locals.
            Action::Return(Form::Function(lambda)) => {
                verify(lambda.captures, unit[code.site].range.clone())
            },
            Action::Return(Form::Arcanum(value)) => operand(value),
            Action::Return(Form::Record(fields)) => fields.iter().map(|(_, v)| operand(v)).sum(),
            Action::Return(Form::List(items)) => items.iter().map(operand).sum(),
            Action::LetRec {
                definitions,
                body,
                save,
            } => {
                let mut count = verify(*save, unit[unit[*body].site].range.clone());
                for (_, t) in definitions {
                    count += verify(t.captures, unit[unit[t.code].site].range.clone());
                }
                count
            },
            Action::Eval { first, save, then } => {
                if let Continuation::Apply(args) = then {
                    let count: usize = args.operands().iter().map(operand).sum();
                    assert_eq!(args.capture_count(), count, "{input} at {args:?}");
                }
                // Only reads following the first input can belong to the continuation.
                verify(
                    *save,
                    unit[unit[*first].site].range.end..unit[code.site].range.end,
                )
            },
            Action::Load { .. }
            | Action::Force(_)
            | Action::Return(Form::Boolean(_) | Form::Null | Form::Integer(_) | Form::String(_)) => {
                0
            },
        };
        assert_eq!(code.capture_count(), count, "{input} at {code:?}");
    }
}

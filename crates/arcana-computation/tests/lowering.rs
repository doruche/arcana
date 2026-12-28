use arcana_computation::{Action, Arithmetic, Continuation, Form, Operand, Unit, lower};
use arcana_parser::Parser;
use arcana_semantics::analyze;
use arcana_source::SourceText;

fn compile(text: &str) -> Unit {
    let ast = Parser::new(&SourceText::new(text)).parse().unwrap();
    lower(&analyze(&ast).unwrap())
}

#[test]
fn a_recursive_alias_has_code_but_a_forwarded_operand_reuses_the_local() {
    let unit = compile("[a, b, arcanum a] where { a = b, b = a }");
    let group = &unit[unit.root().code];
    let Action::LetRec {
        definitions,
        body,
        save,
    } = &group.action
    else {
        panic!()
    };
    let &[(a, first), (b, second)] = definitions.as_slice() else {
        panic!()
    };
    for (template, name, local) in [(first, "b", b), (second, "a", a)] {
        let code = &unit[template.code];
        assert_eq!(unit.text(&unit[code.site].range), name);
        assert!(matches!(code.action, Action::Force(id) if id == local));
        assert!(unit.captures(template.captures).eq([local]));
    }
    // Each alias captures one binding. The body captures both, even
    // though it reads `a` twice.
    assert_eq!(save.len(), 2);
    assert_eq!(group.capture_count(), 4);
    let Action::Return(Form::List(items)) = &unit[*body].action else {
        panic!()
    };
    let &[Operand::Reuse(x), Operand::Reuse(y), Operand::Delay(token)] = items.as_slice() else {
        panic!()
    };
    assert_eq!((x, y), (a, b));
    assert!(
        matches!(unit[token.code].action, Action::Return(Form::Arcanum(Operand::Reuse(id))) if id == a)
    );
    assert_eq!(unit.entries().len(), 5);
}

#[test]
fn call_sites_describe_the_source_of_a_suspension() {
    let unit = compile("|f| [f(), f() where {}, (f()), f]");
    let Action::Return(Form::Function(lambda)) = &unit[unit.root().code].action else {
        panic!()
    };
    let Action::Return(Form::List(items)) = &unit[lambda.body].action else {
        panic!()
    };
    let [
        Operand::Delay(call),
        Operand::Delay(group),
        Operand::Delay(paren),
        Operand::Reuse(_),
    ] = items.as_slice()
    else {
        panic!()
    };
    assert!(unit[call.origin].is_call);
    assert!(!unit[group.origin].is_call);
    assert!(unit[paren.origin].is_call);
    assert_ne!(call.origin, paren.origin);
    assert_eq!(unit.text(&unit[paren.origin].range), "f()");
}

#[test]
fn selecting_a_literal_branch_preserves_its_delay_and_removes_unused_inputs() {
    let unit = compile("|f, x, y| || f(x, if true then (if false then y else x) else null)");
    let Action::Return(Form::Function(outer)) = &unit[unit.root().code].action else {
        panic!()
    };
    let &[f, x, _] = outer.parameters.as_ref() else {
        panic!()
    };
    let Action::Return(Form::Function(inner)) = &unit[outer.body].action else {
        panic!()
    };
    assert!(unit.captures(inner.captures).eq([f, x]));
    let Action::Eval {
        save,
        then: Continuation::Apply(args),
        ..
    } = &unit[inner.body].action
    else {
        panic!()
    };
    assert!(unit.captures(*save).eq([x]));
    let &[Operand::Reuse(direct), Operand::Delay(selected)] = args.operands() else {
        panic!()
    };
    assert_eq!(direct, x);
    assert_eq!(args.capture_count(), 1);
    assert!(unit.captures(selected.captures).eq([x]));
    let origin = &unit[selected.origin];
    assert_eq!(
        unit.text(&origin.range),
        "if true then (if false then y else x) else null"
    );
    let code = &unit[selected.code];
    assert!(matches!(code.action, Action::Force(local) if local == x));
    assert_eq!(unit.text(&unit[code.site].range), "x");
    assert_eq!(unit.entries().len(), 5);
}

#[test]
fn a_selected_call_keeps_the_conditional_as_the_delayed_origin() {
    let unit = compile("if false then <missing> else (|| 1 / 0)()");
    let root = unit.root();
    let code = &unit[root.code];
    assert!(!unit[root.origin].is_call);
    assert!(unit[code.site].is_call);
    assert_eq!(unit.text(&unit[code.site].range), "(|| 1 / 0)()");
    assert!(
        !unit
            .entries()
            .any(|(_, c)| matches!(c.action, Action::Load { .. }))
    );
}

#[test]
fn each_call_owns_a_continuation_and_its_arguments_stay_lazy() {
    let unit = compile("f(x)(1/0) where { x = null, f = |a| |b| a }");
    let Action::LetRec {
        definitions, body, ..
    } = &unit[unit.root().code].action
    else {
        panic!()
    };
    let (x, f) = (definitions[0].0, definitions[1].0);
    let Action::Eval {
        first,
        save,
        then: Continuation::Apply(outer),
    } = &unit[*body].action
    else {
        panic!()
    };
    assert!(unit.captures(*save).next().is_none());
    let [Operand::Delay(arg)] = outer.operands() else {
        panic!()
    };
    assert!(matches!(
        unit[arg.code].action,
        Action::Eval {
            then: Continuation::Arithmetic {
                op: Arithmetic::Divide,
                ..
            },
            ..
        }
    ));
    let Action::Eval {
        first: callee,
        save,
        then: Continuation::Apply(inner),
    } = &unit[*first].action
    else {
        panic!()
    };
    assert!(matches!(unit[*callee].action, Action::Force(id) if id == f));
    assert!(unit.captures(*save).eq([x]));
    assert!(matches!(inner.operands(), [Operand::Reuse(id)] if *id == x));
}

#[test]
fn waiting_for_a_callee_and_preparing_arguments_use_different_capture_counts() {
    let unit = compile("|f, x, y| f(x, [x, y], [x, x])");
    let Action::Return(Form::Function(lambda)) = &unit[unit.root().code].action else {
        panic!()
    };
    let call = &unit[lambda.body];
    let Action::Eval {
        save,
        then: Continuation::Apply(args),
        ..
    } = &call.action
    else {
        panic!()
    };
    assert!(
        unit.captures(*save)
            .eq(lambda.parameters[1..].iter().copied())
    );
    // Save x and y once each while waiting for f.
    assert_eq!(call.capture_count(), 2);
    // Forward x once, capture x and y for [x, y], then x once for [x, x].
    assert_eq!(args.capture_count(), 3);
}

#[test]
fn lowering_does_not_resolve_sources_or_parse_decimal_digits() {
    let digits = "0".repeat(100_000);
    let unit = compile(&format!("\u{feff}{{e\u{301}: <./猫.arc>, n: {digits}}}"));
    let Action::Return(Form::Record(fields)) = &unit[unit.root().code].action else {
        panic!()
    };
    let [(name, Operand::Delay(file)), (_, Operand::Delay(number))] = fields.as_slice() else {
        panic!()
    };
    assert_eq!(&**name, "é");
    let Action::Load { content } = &unit[file.code].action else {
        panic!()
    };
    assert_eq!(unit.text(content), "./猫.arc");
    assert_eq!(unit.text(&unit[file.origin].range), "<./猫.arc>");
    let Action::Return(Form::Integer(spelling)) = &unit[number.code].action else {
        panic!()
    };
    assert_eq!(unit.text(spelling), digits);
}

#[test]
fn deep_closures_share_a_large_static_set_of_free_locals() {
    let n = 10_000;
    let names = (0..n)
        .map(|i| format!("x{i}"))
        .collect::<Vec<_>>()
        .join(",");
    let unit = compile(&format!("|{names}| {}[{names}]", "|| ".repeat(n)));
    let Action::Return(Form::Function(lambda)) = &unit[unit.root().code].action else {
        panic!()
    };
    assert_eq!(lambda.parameters.len(), n);
    assert!(unit.captures(lambda.captures).next().is_none());
    let Action::Return(Form::Function(nested)) = &unit[lambda.body].action else {
        panic!()
    };
    let mut captured: Vec<_> = unit.captures(nested.captures).collect();
    captured.sort_unstable();
    assert_eq!(captured, lambda.parameters.as_ref());
    assert_eq!(unit.entries().len(), n + 2);
}

#[test]
fn declaration_and_capture_order_follow_the_tree_even_if_tables_do_not() {
    use arcana_bound::builder::Builder;
    use arcana_bound::{BindingKind, ExprKind, Name};

    let mut builder = Builder::new(&SourceText::new("|x, y| (|z| x)(y)"));
    // Both bindings and sibling expressions are emitted out of order.
    let [z, y, x] = [("z", 9), ("y", 4), ("x", 1)].map(|(name, pos)| {
        let id = builder.declare(Name {
            normalized: name.into(),
            range: pos..pos + 1,
        });
        builder.bind(id, BindingKind::Parameter);
        id
    });
    let argument = builder.expression(15..16, ExprKind::Reference(y));
    let body = builder.expression(12..13, ExprKind::Reference(x));
    let callee = builder.expression(
        8..13,
        ExprKind::Lambda {
            parameters: vec![z],
            body,
        },
    );
    let call = builder.expression(
        7..17,
        ExprKind::Call {
            callee,
            arguments: vec![argument],
        },
    );
    let root = builder.expression(
        0..17,
        ExprKind::Lambda {
            parameters: vec![x, y],
            body: call,
        },
    );
    let unit = lower(&builder.finish(root));
    let Action::Return(Form::Function(lambda)) = &unit[unit.root().code].action else {
        panic!()
    };
    let &[x, y] = lambda.parameters.as_ref() else {
        panic!()
    };
    let Action::Eval { first, save, .. } = unit[lambda.body].action else {
        panic!()
    };
    let Action::Return(Form::Function(lambda)) = &unit[first].action else {
        panic!()
    };
    assert!(x < y && y < lambda.parameters[0]);
    assert!(unit.captures(lambda.captures).eq([x]));
    assert!(unit.captures(save).eq([y]));
}

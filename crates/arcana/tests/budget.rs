//! Interruptions must leave the same observable results as ordinary demands.

use arcana::{ErrorKind, View, evaluate};

#[test]
fn every_interruption_point_allows_retry_with_lexical_scope_and_sharing_intact() {
    let source = "{ result: f(42), shared: a } where {
        a = arcanum 1,
        f = |n| if [n, a] == [42, a] then a else arcanum null,
    }";
    // Try each boundary until the observation fits. This includes the
    // updates between the nested comparison, argument and result cells.
    for limit in 0..1000 {
        let mut eval = evaluate(source).unwrap();
        let View::Record(root) = eval.observe(eval.root()).unwrap() else {
            panic!()
        };
        let result = root.get("result").unwrap();
        let mut steps = limit;
        let attempt = eval.observe_with_budget(result, &mut steps).unwrap();
        let View::Arcanum(token) = eval.observe(result).unwrap() else {
            panic!()
        };
        let View::Arcanum(shared) = eval.observe(root.get("shared").unwrap()).unwrap() else {
            panic!()
        };
        assert_eq!(shared.identity(), token.identity());
        if let Some(view) = attempt {
            let View::Arcanum(observed) = view else {
                panic!()
            };
            assert_eq!(shared.identity(), observed.identity());
            assert!(limit > 0);
            return;
        }
        assert_eq!(steps, 0);
    }
    panic!("finite observation never completed");
}

#[test]
fn the_first_uninterrupted_demand_identifies_a_cycle_of_aliases() {
    let source = "[a, b] where { a = b, b = a }";
    for limit in 0..100 {
        let mut eval = evaluate(source).unwrap();
        eval.set_collection_policy(arcana::CollectionPolicy::Stress);
        let View::List(items) = eval.observe(eval.root()).unwrap() else {
            panic!()
        };
        let [a, b] = [0, 1].map(|i| items.get(i).unwrap());
        let [a_rhs, b_rhs] = [a, b].map(|v| eval.origin(v).unwrap().range());
        assert_eq!(&source[a_rhs.clone()], "b");
        assert_eq!(&source[b_rhs.clone()], "a");

        // Switching to b after cancellation must find both definitions
        // suspended. Once either demand reaches the cycle, both save it.
        let mut steps = limit;
        let attempt = eval.observe_with_budget(a, &mut steps);
        let cause = match &attempt {
            Ok(None) => b_rhs,
            Err(error) => {
                assert_eq!(error.kind(), ErrorKind::CyclicDemand);
                assert_eq!(error.diagnostics()[0].range, a_rhs);
                a_rhs
            },
            Ok(Some(_)) => panic!("the cycle cannot produce a value"),
        };
        eval.collect_garbage();
        for value in [b, a] {
            let error = eval.observe(value).unwrap_err();
            assert_eq!(error.kind(), ErrorKind::CyclicDemand);
            assert_eq!(error.diagnostics()[0].range, cause);
        }
        if attempt.is_err() {
            return;
        }
    }
    panic!("cycle never detected");
}

#[test]
fn interrupted_demand_does_not_poison_a_real_error_or_other_observations() {
    let mut eval = evaluate(
        "{ loop: f(), bad: x, ok: false } where {
            f = || f(), x = (1 + 2) / 0,
        }",
    )
    .unwrap();
    let mut steps = 1000;
    let Some(View::Record(root)) = eval.observe_with_budget(eval.root(), &mut steps).unwrap()
    else {
        panic!()
    };
    assert!(steps < 1000);
    for _ in 0..2 {
        assert!(
            eval.observe_with_budget(root.get("loop").unwrap(), &mut steps)
                .unwrap()
                .is_none()
        );
        assert_eq!(steps, 0);
        steps = 1000;
    }
    let bad = root.get("bad").unwrap();
    let mut short = 2;
    assert!(eval.observe_with_budget(bad, &mut short).unwrap().is_none());
    assert_eq!(
        eval.observe_with_budget(bad, &mut steps)
            .unwrap_err()
            .kind(),
        ErrorKind::DivisionByZero
    );
    assert_eq!(
        eval.observe(bad).unwrap_err().kind(),
        ErrorKind::DivisionByZero
    );
    assert!(matches!(
        eval.observe(root.get("ok").unwrap()),
        Ok(View::Boolean(false))
    ));
    let foreign = evaluate("true").unwrap().root();
    assert_eq!(
        eval.observe_with_budget(foreign, &mut short)
            .unwrap_err()
            .kind(),
        ErrorKind::ForeignHandle
    );
}

#[test]
fn exhausted_work_budgets_stop_large_transitions_before_allocation() {
    use arcana::{CollectionPolicy, evaluate_with};
    use arcana_project::Projects;

    let source = format!(
        r#"{{
            points: <core/string.arc>.to_code_points("{}"),
            wide: [{}],
            huge: <core/list.arc>.generate({}, 1 / 0),
        }}"#,
        "a".repeat(65536),
        "true,".repeat(2048),
        usize::MAX
    );
    for policy in [CollectionPolicy::Automatic, CollectionPolicy::Stress] {
        let mut eval = evaluate_with(&source, ".", Projects::default()).unwrap();
        eval.set_collection_policy(policy);
        let View::Record(fields) = eval.observe(eval.root()).unwrap() else {
            panic!()
        };
        let points = fields.get("points").unwrap();
        let wide = fields.get("wide").unwrap();
        let mut work = 256;
        assert!(
            eval.observe_with_budget(points, &mut work)
                .unwrap()
                .is_none()
        );
        assert_eq!(work, 0);
        assert_eq!(eval.statistics().generators_allocated, 0);
        let before = eval.statistics();
        let mut work = 256;
        assert!(eval.observe_with_budget(wide, &mut work).unwrap().is_none());
        assert_eq!(work, 0);
        assert_eq!(before.cells_allocated, eval.statistics().cells_allocated);
        eval.collect_garbage();

        // The logical length does not describe work done by generate.
        let mut work = 1024;
        assert!(matches!(
            eval.observe_with_budget(fields.get("huge").unwrap(), &mut work),
            Ok(Some(View::List(xs))) if xs.len() == usize::MAX
        ));
        assert!(matches!(eval.observe(points), Ok(View::List(xs)) if xs.len() == 65536));
        assert!(matches!(eval.observe(wide), Ok(View::List(xs)) if xs.len() == 2048));
        // An already computed shape is still cheap to observe.
        assert!(matches!(
            eval.observe_with_budget(wide, &mut work),
            Ok(Some(View::List(_)))
        ));
        assert!(work > 0);
    }
}

#[test]
fn a_literal_estimate_uses_the_selected_digits_only() {
    let large = "9".repeat(65_536);
    let mut eval = evaluate(format!(
        "[if true then 007 else {large}, if false then 007 else {large}]"
    ))
    .unwrap();
    let View::List(items) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    let mut work = 128;
    assert!(matches!(
        eval.observe_with_budget(items.get(0).unwrap(), &mut work),
        Ok(Some(View::Number(n))) if n.as_i64() == Some(7)
    ));
    let mut work = 128;
    assert!(
        eval.observe_with_budget(items.get(1).unwrap(), &mut work)
            .unwrap()
            .is_none()
    );
    assert_eq!(work, 0);
}

#[test]
fn interruption_during_rapid_growth_allows_an_unlimited_retry() {
    use arcana::evaluate_with;
    use arcana_project::Projects;
    let mut eval = evaluate_with(
        r#"[grow(20), square(17)] where {
            grow = |n| if n == 0 then "a" else (cat([x,x]) where { x = grow(n-1) }),
            cat = <core/string.arc>.concat,
            square = |n| if n == 0 then 2 else (x * x where { x = square(n-1) }),
        }"#,
        ".",
        Projects::default(),
    )
    .unwrap();
    let View::List(items) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    for (i, item) in items.iter().enumerate() {
        let mut work = 1024;
        let before = eval.statistics();
        assert!(eval.observe_with_budget(item, &mut work).unwrap().is_none());
        assert_eq!(work, 0);
        assert!(eval.statistics().steps - before.steps < 1024);
        eval.collect_garbage();
        let view = eval.observe(item).unwrap();
        if i == 0 {
            assert!(matches!(view, View::String(s) if s.len() == 1 << 20));
        } else {
            assert!(matches!(view, View::Number(n) if n.numerator().bits() == (1 << 17) + 1));
        }
    }
}

#[test]
fn one_delayed_element_can_require_a_wide_environment() {
    let names: Vec<_> = (0..2048).map(|i| format!("x{i}")).collect();
    let definitions: String = names.iter().map(|x| format!("{x} = 1,")).collect();
    let mut eval = evaluate(format!(
        "{{ narrow: [{}] }} where {{ {definitions} }}",
        names.join(" + ")
    ))
    .unwrap();
    let View::Record(fields) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    let narrow = fields.get("narrow").unwrap();
    let before = eval.statistics();
    let mut work = 256;
    assert!(
        eval.observe_with_budget(narrow, &mut work)
            .unwrap()
            .is_none()
    );
    assert_eq!(work, 0);
    let after = eval.statistics();
    assert_eq!(after.cells_allocated, before.cells_allocated);
    assert_eq!(after.env_nodes_allocated, before.env_nodes_allocated);
    assert_eq!(after.env_node_requests, before.env_node_requests);

    eval.collect_garbage();
    let View::List(list) = eval.observe(narrow).unwrap() else {
        panic!()
    };
    assert_eq!(list.len(), 1);
    eval.collect_garbage();
    assert!(matches!(
        eval.observe(list.get(0).unwrap()), Ok(View::Number(n)) if n.as_i64() == Some(2048)
    ));
}

#[test]
fn entering_a_recursive_group_accounts_for_the_body_before_allocation() {
    const BUDGET: usize = 40;
    let names: Vec<_> = (0..256).map(|i| format!("x{i}")).collect();
    let definitions: String = names.iter().map(|x| format!("{x} = 1,")).collect();
    let mut closed = evaluate(format!("[] where {{ {definitions} }}")).unwrap();
    let mut work = BUDGET;
    assert!(matches!(
        closed.observe_with_budget(closed.root(), &mut work),
        Ok(Some(View::List(xs))) if xs.is_empty()
    ));

    // The same budget cannot cover projecting 128 bindings for the body.
    // Stop before allocating any of the group's cells.
    let mut eval = evaluate(format!(
        "[{}] where {{ {definitions} }}",
        names[..128].join(",")
    ))
    .unwrap();
    let before = eval.statistics();
    let mut work = BUDGET;
    assert!(
        eval.observe_with_budget(eval.root(), &mut work)
            .unwrap()
            .is_none()
    );
    assert_eq!(work, 0);
    let after = eval.statistics();
    assert_eq!(after.cells_allocated, before.cells_allocated);
    assert_eq!(after.env_nodes_allocated, before.env_nodes_allocated);
    assert_eq!(after.env_node_requests, before.env_node_requests);

    eval.collect_garbage();
    assert!(matches!(eval.observe(eval.root()), Ok(View::List(xs)) if xs.len() == 128));
}

#[test]
fn retry_can_rebuild_a_recursive_group_collected_before_the_body_ran() {
    let mut eval = evaluate(
        "a == b and (decipher b) == a and not (b == c) where {
            a = b, b = arcanum a, c = arcanum null,
        }",
    )
    .unwrap();
    let before = eval.statistics();
    // Start the root and enter LetRec, then cancel before entering its body.
    let mut work = 2;
    assert!(
        eval.observe_with_budget(eval.root(), &mut work)
            .unwrap()
            .is_none()
    );
    assert_eq!(
        eval.statistics().cells_allocated,
        before.cells_allocated + 3
    );
    eval.collect_garbage();
    assert_eq!(eval.statistics().heap, before.heap);

    eval.set_collection_policy(arcana::CollectionPolicy::Stress);
    assert!(matches!(eval.observe(eval.root()), Ok(View::Boolean(true))));
}

#[test]
fn resuming_a_call_checks_the_work_to_delay_its_arguments() {
    // Each of two arguments captures the same 1,024 bindings. The union
    // fits the budget, but preparing those arguments would exceed it.
    let names: Vec<_> = (0..1024).map(|i| format!("x{i}")).collect();
    let definitions: String = names.iter().map(|x| format!("{x} = 1 / 0,")).collect();
    let reads = names.join(",");
    let input = format!("{{ call: (|x, y| 42)([{reads}], [{reads}]) }} where {{ {definitions} }}");
    let mut eval = evaluate(input).unwrap();
    eval.set_collection_policy(arcana::CollectionPolicy::Stress);
    let View::Record(root) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    let call = root.get("call").unwrap();
    let before = eval.statistics();
    let mut work = 300;
    assert!(eval.observe_with_budget(call, &mut work).unwrap().is_none());
    assert_eq!(work, 0);
    let after = eval.statistics();
    assert!(after.steps >= before.steps + 3);
    assert_eq!(after.cells_allocated, before.cells_allocated);
    eval.collect_garbage();
    assert!(matches!(eval.observe(call), Ok(View::Number(n)) if n.as_i64() == Some(42)));
}

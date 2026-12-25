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
        ErrorKind::ForeignValue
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

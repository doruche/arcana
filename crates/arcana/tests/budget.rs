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

use std::fmt::Write;

use arcana::{ErrorKind, View, evaluate};
use num_bigint::BigUint;

#[test]
fn recursive_calls_can_return_through_many_pending_additions() {
    let source = "count(10000) where {
        count = |n| if n == 0 then 0 else 1 + count(n - 1),
    }";
    let mut eval = evaluate(source).unwrap();
    let View::Number(n) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    assert_eq!(n.as_i64(), Some(10_000));
}

#[test]
fn long_chains_of_pending_updates_remember_the_same_failure() {
    let mut source = String::from("{ start: x0, middle: x5000, ok: true } where {");
    for i in 0..10_000 {
        write!(source, "x{i} = x{},", i + 1).unwrap();
    }
    source.push_str("x10000 = 1 / 0 }");
    let mut eval = evaluate(source).unwrap();
    let View::Record(fields) = eval.observe(eval.root()).unwrap() else {
        panic!()
    };
    for name in ["start", "middle", "start"] {
        let error = eval.observe(fields.get(name).unwrap()).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::DivisionByZero);
    }
    assert!(matches!(
        eval.observe(fields.get("ok").unwrap()),
        Ok(View::Boolean(true))
    ));
}

#[test]
fn comparing_deep_collections_and_dropping_them_use_bounded_host_stack() {
    let nested = format!("{}true{}", "[".repeat(10_000), "]".repeat(10_000));
    let mut eval = evaluate(format!("x == x where {{ x = {nested} }}")).unwrap();
    assert!(matches!(eval.observe(eval.root()), Ok(View::Boolean(true))));
}

#[test]
fn consecutive_fibonacci_ratios_have_a_long_common_continued_fraction() {
    let (mut a, mut b) = (BigUint::from(0u8), BigUint::from(1u8));
    for _ in 0..10_000 {
        (a, b) = (b.clone(), a + b);
    }
    // For even n, F(n)/F(n+1) is below the next ratio.
    let source = format!("{a} / {b} < {b} / {}", &a + &b);
    let mut eval = evaluate(source).unwrap();
    assert!(matches!(eval.observe(eval.root()), Ok(View::Boolean(true))));
}

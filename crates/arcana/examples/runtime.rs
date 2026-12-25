//! Repeatable workloads for comparing interpreter costs across changes.
//! Each case runs in a fresh evaluation and checks its own result.

use std::error::Error;
use std::fmt::Write;
use std::time::Instant;

use arcana::{CollectionPolicy, View, evaluate_with};
use arcana_project::Projects;

fn main() -> Result<(), Box<dyn Error>> {
    let mut args = std::env::args().skip(1);
    let case = args.next().unwrap_or_else(|| "tail".into());
    let n = args
        .next()
        .map(|s| s.parse::<usize>())
        .transpose()?
        .unwrap_or(100);
    let policy = match args.next().as_deref() {
        None | Some("auto") => CollectionPolicy::Automatic,
        Some("disabled") => CollectionPolicy::Disabled,
        Some("stress") => CollectionPolicy::Stress,
        _ => return Err("expected auto, disabled or stress".into()),
    };
    if args.next().is_some() || n == 0 {
        return Err("usage: runtime <workload> <positive size> [auto|disabled|stress]".into());
    }
    let source = workload(&case, n)?;
    let mut eval = evaluate_with(source, ".", Projects::default())?;
    eval.set_collection_policy(policy);
    let start = Instant::now();
    let result = eval.observe(eval.root())?;
    let elapsed = start.elapsed();
    assert!(matches!(result, View::Boolean(true)), "{case}: {result:?}");
    println!(
        "{case} n={n} {policy:?} observation={elapsed:?}\n{:#?}",
        eval.statistics()
    );
    Ok(())
}

fn workload(case: &str, n: usize) -> Result<String, Box<dyn Error>> {
    let mut bindings = format!(
        "n = {n}, list = <core/list.arc>, record = <core/record.arc>, graph = <std/graph.arc>,"
    );
    let check = match case {
        "tail" => {
            bindings.push_str(" go = |i| if i == 0 then true else go(i - 1),");
            "go(n)"
        },
        "stack" => {
            bindings.push_str(" go = |i| if i == 0 then 0 else 1 + go(i - 1),");
            "go(n) == n"
        },
        "join" => {
            bindings.push_str(
                " leaf = [1], go = |i, xs|
                if i == 0 then list.length(xs) == n
                else if list.length(xs) >= 0 then go(i - 1, list.concat([xs, leaf]))
                else false,",
            );
            "go(n, [])"
        },
        "buffers" => {
            write!(
                bindings,
                r#" text = "{}", s = <core/string.arc>,"#,
                "a".repeat(65536)
            )?;
            bindings.push_str(
                " go = |i| if i == 0 then true
                else if s.length(text) == 65536 then go(i - 1) else false,",
            );
            "go(n)"
        },
        "fold" => "list.foldl(list.range(0, n), 0, |a, b| a + b) == n * (n - 1) / 2",
        "any" => "not list.any(list.range(0, n), |i| i == n)",
        "string" => {
            write!(bindings, r#" x = "{}", "#, "a".repeat(n))?;
            r#"not <core/string.arc>.contains(x, "b")"#
        },
        "merge" => {
            for prefix in ["a", "b"] {
                write!(bindings, "{prefix} = {{")?;
                for i in 0..n {
                    write!(bindings, "{prefix}{i}: 1 / 0,")?;
                }
                bindings.push_str("},");
            }
            "record.length(record.merge(a, b)) == 2 * n"
        },
        "ring" | "clique" => {
            let edges = if case == "ring" {
                "[v[(i + 1) % n]]"
            } else {
                "v"
            };
            write!(bindings, " v = list.generate(n, |i| arcanum {edges}),")?;
            "list.length(graph.reachable(v[0], |node| decipher node)) == n"
        },
        _ => {
            return Err(
                "expected tail, stack, join, buffers, fold, any, string, merge, ring or clique"
                    .into(),
            );
        },
    };
    Ok(format!("{check} where {{ {bindings} }}"))
}

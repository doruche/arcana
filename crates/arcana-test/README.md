# arcana-test

Interpret the root of an Arcana evaluation as a test suite.
Records group named tests in field order.
An Arcanum represents one case whose payload is a record with a Boolean
`check` field.
The toolchain's `<test/main.arc>` provides `assert(condition)` and
`equal(actual, expected)` to construct these values.

```rust
use arcana_test::{Filter, Mode, Outcome, run};

let mut eval = arcana::evaluate("{
    arithmetic: { third: arcanum { check: 1 / 3 * 3 == 1 } },
    other: 1 / 0,
}")?;
let filter: Filter = "arithmetic".parse().unwrap();
let report = run(&mut eval, Mode::Run, Some(&filter));
assert!(report.is_success());
assert_eq!(report.entries[0].path, "arithmetic.third");
assert!(matches!(report.entries[0].outcome, Outcome::Passed));
# Ok::<(), arcana::Error>(())
```

Use `arcana::load_with` and a dependency provider for file entries.
The caller chooses the entry, presents the report and decides whether to
observe optional failure information in the same evaluation.

## Observation rules

A filter selects an exact path of NFC field names and leaves siblings
outside that path alone.
Listing stops at each Arcanum, even if its payload would fail.
Running a case observes its payload and then `check`.
Only `true` passes.
A false check retains handles for optional `message` and `details` fields.
The runner never demands them for reporting.

Each path counts separately, even if two fields share a group or a case.
A record already on the current path makes that branch invalid.
A failed observation or an invalid branch leaves independent siblings runnable.
An empty selection is unsuccessful.

Fresh groups can grow without bound and even a finite graph can produce
exponentially many paths.
The runner stops the entire traversal at 1,024 nested groups, 100,000 node
visits or 8 MiB of cumulative UTF-8 path lengths, whichever runs out first.
This sets `Report::limit` and makes `is_success()` false, even if all
previously visited cases passed.
The limits apply to the selected traversal.
Individual observations can still diverge.

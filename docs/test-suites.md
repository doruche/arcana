# Writing Arcana tests

With the [CLI](../crates/arcana-cli/README.md) on your path, create a project
and run its first test.

```sh
arcana new demo
cd demo
arcana test
```

```text
PASS     answer

1 passed, 0 failed
```

The [model](../crates/arcana-cli/src/template/main.arc) exports a record
with an `answer` field.
The [test entry](../crates/arcana-cli/src/template/tests/main.arc) imports
the model and the toolchain's [test library](../library/test/main.arc).

```arcana
{
    answer: test.equal(model.answer, 42),
} where {
    test = <test/main.arc>,
    model = <../main.arc>,
}
```

Try changing the model's answer to `13` and running `arcana test` again.
The failure points to the assertion and shows both values.

```text
FAIL     answer
  ╭▸ tests/main.arc:2:13
  │
2 │     answer: test.equal(model.answer, 42),
  ╰╴            ━━━━━━━━━━━━━━━━━━━━━━━━━━━━
  actual    13
  expected  42

0 passed, 1 failed
```

Restore the answer to `42` before adding more groups.

## Organizing a suite

`arcana test` runs `tests/main.arc` in the [nearest project](projects.md).
An existing project can add this file without changing its manifest.
To run a single file from any directory, pass its path explicitly.
Even a standalone file can use `<test/main.arc>`.

Each record groups cases or other groups.
Field names form dot-separated paths.
To add a separate file to a suite, reference it from the entry.
Files placed alongside the entry are loaded only if demanded.

For example, save the following as `tests/numbers.arc`.

```arcana
{
    thirds: test.equal(1 / 3 * 3, 1),
    ordered: test.assert(1 / 3 < 1 / 2),
} where {
    test = <test/main.arc>,
}
```

Add `numbers: <./numbers.arc>,` to the record in `tests/main.arc`.
These commands list the whole suite, check the group, check one case and
run the separate file as its own suite.

```sh
arcana test --list
arcana test --filter numbers
arcana test --filter numbers.thirds
arcana test tests/numbers.arc
```

A filter follows exact Arcana identifiers with the same NFC comparison
as field selection.
Selecting `numbers.thirds` leaves `answer` and `numbers.ordered` alone
unless the selected computation needs them.
The frontend still checks the entire syntax and static semantics of each
file it opens.

The whole run shares one evaluation.
A suite can use closures, compute its groups and share model instances.
The [route suite](../examples/route/tests/main.arc) calls the same function
for Meadow and Harbor.
Each group verifies the name, the move to a different stop and the return
to the original Arcanum after two moves.
The [Earth suite](../examples/dependencies/app/tests/main.arc) checks a
model shared across independent projects.

## Case protocol

The [runner](../crates/arcana-test/README.md) treats an Arcanum as a case.
Its payload must be a record with a Boolean `check`.
A suite may also consist of a single Arcanum, displayed as `<root>`.
Any Arcana expression that produces this structure works.

| Constructor | Predicate | Optional failure data |
| --- | --- | --- |
| `test.assert(condition)` | `condition` | None |
| `test.equal(actual, expected)` | `actual == expected` | Both arguments in `details` |

Equality follows the [language rules](../reference/dynamic-semantics.md#equality).
For example, `test.equal(1, true)` reports `FAIL` with both values because
different kinds are unequal.
Comparing two functions reports `ERROR` because the comparison cannot
produce a Boolean.
To check a domain error, compare the value that represents it in the model.

A custom assertion can supply a `message` string and a `details` record.

```arcana
{
    probability: between(1 / 3, 0, 1),
} where {
    between = |value, lower, upper| arcanum {
        check: lower <= value and value <= upper,
        message: "Outside the expected interval",
        details: { value: value, lower: lower, upper: upper },
    },
}
```

Listing stops at the outer Arcanum, so a listed case can still have an
invalid payload.
Running observes the payload and demands the outer value of `check`.
Arcana's ordinary demand rules determine which parts of the computation
are needed.

| Result | Meaning |
| --- | --- |
| `PASS` | The check yielded `true`. |
| `FAIL` | The check yielded `false`. |
| `ERROR` | A required computation failed. |
| `INVALID` | The structure or selection violates the protocol, including a non-Boolean check. |

Each field path counts separately, even for aliases of one case or group.
Revisiting an ancestor group on the same path makes that branch invalid.
Other branches continue after any of these outcomes.
An empty selection, a missing path and an incomplete traversal all fail the run.

## Diagnostics and limits

In a terminal, `FAIL` highlights the assertion and `INVALID` labels the
expression that violated the protocol.
For `ERROR`, the CLI points to the failing computation and shows the locations
that led to it, even across files.
Long paths show the first and last few locations.
The [color option](../crates/arcana-cli/README.md#terminal-output) also lets
you capture the annotated presentation with `arcana test --color always`.

The CLI finishes judgment before inspecting optional fields on failed cases.
An error while reading a detail leaves the original failure intact.
Previews limit interpreter work, depth, member count and text length.
A single step such as copying a large string can consume multiple units
of the [observation budget](../crates/arcana/docs/evaluation.md#control-and-updates).
If a detail exceeds its allowance, the CLI prints `<step limit>` and can
still show the remaining fields.
Arcanums receive local numbers within one failure so that repeated
identities are visible without opening their payloads.

The [runner's limits](../crates/arcana-test/README.md#observation-rules)
bound traversal of generated suites and shared groups with many paths.
The CLI reports a stopped traversal and omits partial results.
A particular test or the computation that creates a group can still diverge.
Even a single interpreter step can perform file I/O or expensive arithmetic.
Run only trusted sources.

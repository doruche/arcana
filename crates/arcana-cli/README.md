# arcana-cli

Run these examples from the workspace root.

```sh
cargo build --locked --bin arcana
target/debug/arcana --help
target/debug/arcana help resolve
```

For local file references, write `<./city.arc>` for a sibling and
`<./geo/city.arc>` for a file in a subdirectory.
The spelling `<geo/city.arc>` selects the dependency named `geo`.

## Terminal output

By default, Arcana checks stdout and stderr separately for terminal support.
For example, redirecting token output to a file still lets you see annotated
errors in the terminal.
Pass `--color` before or after the subcommand to override automatic detection.

| Option | Behavior |
| --- | --- |
| `--color auto` | Use terminal colors when available and respect `NO_COLOR` and `CLICOLOR_FORCE`. |
| `--color always` | Force colors and annotated diagnostics even when piping output. |
| `--color never` | Disable colors and keep source annotations on a terminal. |

Plain redirected diagnostics use a compact location-first format.
They escape control characters in file names, including line breaks.
The data on stdout from `resolve`, `inspect` and `test --list -q` stays plain
in all modes.

## Projects and references

`arcana new <path>` creates a project with a sample model and a test.
It creates missing parent directories and requires the destination itself
to be new.
The project contains an `arcana.toml` with an empty dependency table,
[main.arc](src/template/main.arc) and [tests/main.arc](src/template/tests/main.arc).
The test imports the model and uses the toolchain's `<test/main.arc>` library
to check its `answer` field.

`arcana init [path]` creates an `arcana.toml` containing an empty
`[dependencies]` table.
The path defaults to the current directory.
The command creates missing directories, preserves existing source files
and refuses to overwrite a manifest.
Both commands warn when the new project is nested under another project.
Files in the new project then use the new manifest for dependency names.

`arcana resolve [--from FILE] '<name/path>'` prints the resolved target.
Quote the reference to keep the shell from interpreting the angle brackets.
By default, resolution begins in the current working directory.
Pass an existing file to `--from` to use its canonical parent directory.
For a file, the command checks that it is a regular file, prints its
canonical path and leaves its contents unread.
The path on stdout preserves any line breaks in the file name.

```sh
target/debug/arcana resolve '<./examples/dependencies/world/earth.arc>'
target/debug/arcana resolve '<core/main.arc>'
target/debug/arcana resolve --from examples/dependencies/geography/main.arc \
  '<world/earth.arc>'
```

The first command looks for a local file and the second uses a toolchain
library.
The third command finds the same file as the first through a dependency.
The nearest [manifest](../../examples/dependencies/geography/arcana.toml)
declares the neighboring project under the name `world`.

```toml
[dependencies]
world = { path = "../world" }
```

See [Two paths to Earth](../../examples/dependencies/README.md) for a
working example.

For a runtime function, `resolve` prints the exact native reference.
For example, the following command prints `<native/type>` because the
referring file belongs to the toolchain's core project.

```sh
target/debug/arcana resolve --from library/core/main.arc '<native/type>'
```

## Testing a project

With `arcana` on your path, try a new project in a fresh directory.

```sh
arcana new demo
cd demo
arcana test
arcana test --list
arcana test --filter answer
arcana test tests/main.arc -q
```

`arcana test` finds the nearest project from the current directory,
checks its manifest and runs `tests/main.arc` at that root.
The suite itself selects any other files to load.
Pass a file explicitly to run a different suite, including a standalone
file without a manifest.

The [runner](../arcana-test/README.md) reads records as groups and
Arcanums as cases.
For example, a suite can group several checks under `arithmetic`.

```arcana
{
    arithmetic: {
        sum: test.equal(1 + 2, 3),
        exact: test.assert(1 / 3 * 3 == 1),
    },
} where {
    test = <test/main.arc>,
}
```

`--filter arithmetic` selects the group and `--filter arithmetic.sum` selects
just the first case.
`--list` prints paths without inspecting case payloads.
`-q` or `--quiet` hides passed cases when running or omits the count when
listing.

Passed cases, listed names and summaries go to stdout.
Diagnostics go to stderr.
A false check (`FAIL`), an evaluation error (`ERROR`), an invalid suite
or case (`INVALID`), a missing path or an empty selection returns status 1.
The runner also stops excessively deep or large traversals.
The CLI reports that limit with status 1 and omits the partial results.
Only after the runner finishes judging the selection does the CLI preview
optional messages and details for failed cases.
A malformed filter is a usage error and returns status 2.
See [Writing Arcana tests](../../docs/test-suites.md) for custom cases,
failure diagnostics and examples.
Only run trusted suites.
A test can read files accessible to the process and can diverge.

## Checking and inspecting a source unit

Supply a file or `-` for standard input.
These commands process only the supplied unit.
They leave source references unresolved and perform no evaluation.
The [Rust library](../arcana/README.md) provides evaluation and on-demand
source reference lookup.

| Command | Last stage | Output on success |
| --- | --- | --- |
| `check` | Static analysis | None |
| `inspect tokens` | Parsing | Tokens as the parser reads them |
| `inspect ast` | Parsing | Syntax tree with source ranges |
| `inspect bound` | Static analysis | Resolved expressions and bindings |
| `inspect computation` | Lowering | Demands, deferred work and captured locals |

```sh
printf 'x where { x = y, y = 42 }' | target/debug/arcana check -
printf '城市 <= <=猫>' | target/debug/arcana inspect tokens -
printf 'x where { x = 1 }' | target/debug/arcana inspect bound -
```

The token example prints each token's original half-open byte range, kind,
and quoted spelling.

```text
0..6	Identifier	"城市"
7..9	LtEq	"<="
10..16	SourceRef	"<=猫>"
```

`inspect bound` prints the root ID followed by bindings and expressions.

```text
root e2
b0	10..11	"x" Definition { value: e1 }
e0	0..1	Reference(b0)
e1	14..15	Integer("1")
e2	0..17	Where { body: e0, definitions: [b0] }
```

Here `e0` refers to `b0`, whose right-hand side is `e1`.
The AST display uses `n` IDs for syntax nodes, including grouping nodes.

Use `inspect computation` to see which parts of an expression can run later.

```sh
printf 'f(x) where { x = 000, f = |a| [a, arcanum x] }' | \
  target/debug/arcana inspect computation -
```

```text
root c0
c0	0..46	letrec {l0 = c2 [], l1 = c3 [l0]} in c1 [l1, l0]
c1	0..4	eval c4 save [l0] then Apply [reuse l0]
c2	17..20	return Integer("000")
c3	26..44	return Function [l2] -> c5 [l0]
c4	0..1	force l1
c5	30..44	return List [reuse l2, delay c6 [l0]]
c6	34..43	return Arcanum reuse l0
```

Start at the root `c0`.
Its `letrec` binds locals `l0` and `l1` to the computations for `x` and `f`.
A list of locals immediately following a code ID gives its captures.
For example, `c3 [l0]` keeps `x` available to the function.
The call in `c1` saves `l0` for its argument while `c4` demands `f`.
The function body in `c5` reuses the argument handle for the first element
and delays a fresh Arcanum construction for the second.
Each ID is local to this unit.
Bound IR numbers bindings independently of the locals used in code.

Nested functions can capture the same large group of locals.
For plans with more than 32 locals, the default output gives the count,
for example `[128 locals]`.
Use `arcana inspect computation --full FILE` to expand every capture plan.
The parameter and operand lists are always shown in full.

The range next to a code ID locates the operation.
When an entry or delayed handle originates elsewhere, `origin` gives that
expression's range.
For example, `if true then 007 else 0` produces one integer operation.
Its digits occupy `13..16`, while the root originates at `0..23`.
The inspection formats may change as the toolchain evolves.

## Errors

Errors go to stderr.
The exit status is 1 on a command failure and 2 for invalid command usage.
An invalid UTF-8 sequence is reported at its original byte range.
For valid text, [source coordinates](../arcana-source/README.md#line-and-column-lookup)
count Unicode scalar values starting at one.
The terminal highlights the corresponding display columns in the source,
including wide characters and expanded tabs.
Very large excerpts fall back to the location and message.

Parsing stops at the first error.
With `inspect tokens`, stdout includes all complete tokens read so far.
For example, `[1 2, <a>]` prints tokens through `2`, where the parser expected
a comma or closing bracket.
`check` and the other inspection stages leave stdout empty on a frontend error.

After successful parsing, `check`, `inspect bound` and `inspect computation`
report static errors in source order, with a note on the first occurrence of
each duplicate.
Try checking a duplicate parameter and an unbound name on standard input.

```sh
printf '|x, x| missing' | target/debug/arcana check -
```

In a terminal the two declarations appear together.

```text
error: duplicate parameter 'x'
  ╭▸ <stdin>:1:5
  │
1 │ |x, x| missing
  │  ┬  ━
  │  │
  ╰╴ first parameter 'x' is here

error: unbound name 'missing'
  ╭▸ <stdin>:1:8
  │
1 │ |x, x| missing
  ╰╴       ━━━━━━━
```

Capturing stderr without color yields one line per location.

```text
<stdin>:1:5: error: duplicate parameter 'x'
<stdin>:1:2: note: first parameter 'x' is here
<stdin>:1:8: error: unbound name 'missing'
```

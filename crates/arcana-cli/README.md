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
Output from `fmt`, `resolve`, `inspect` and `test --list -q` stays plain on
stdout in all modes.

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

## Formatting source

```sh
target/debug/arcana fmt --check
target/debug/arcana fmt examples/route/main.arc examples/route/tests/main.arc
printf 'f(x,y)where{x=1}' | target/debug/arcana fmt -
```

`arcana fmt` updates `.arc` files in the nearest project, starting at its root.
It skips nested projects, symbolic links, names beginning with a dot and
directories named `target`.
It includes unreferenced sources and never follows dependency declarations.
Outside a project, supply explicit files or standard input.

Explicit files can belong to different projects or stand alone.
An explicit symbolic link selects its target and the target's settings.
The same canonical file is processed once.
Pass `-` alone to read stdin and write the formatted source to stdout.
Stdin uses the project containing the current directory, if any.

`--check` leaves files untouched and prints one name per input that would
change, using `<stdin>` for standard input.
It returns status 1 for differences or errors.
The command stages changes in temporary files alongside the originals.
An input, configuration or staging error prevents all replacements.
It then checks each original for changed content before replacing it.
Replacement is atomic per file and retains permission bits.
Extended attributes and access control lists may change.
A failure at this stage can leave earlier replacements in place.
On Unix the command refuses to replace a file with multiple hard links.
Unchanged files keep their modification times.

`--line-width` and `--indent-width` override the nearest project's
[formatting settings](../../docs/projects.md#formatting-settings).
The [formatter](../arcana-fmt/README.md#layout) requires valid syntax.
Unresolved names and missing dependencies are fine.
Use a trailing comma to keep a short list of members on separate lines.

## Testing a project

`arcana test` finds the nearest project from the current directory,
checks its manifest and runs `tests/main.arc` at that root.
The suite itself selects any other files to load.
Pass a file explicitly to run a different suite, including a standalone
file without a manifest.

From the workspace root, list the cases in a group, run one case and
run the [route suite](../../examples/route/tests/main.arc) on its own.

```sh
target/debug/arcana test --list --filter route.harbor -q
target/debug/arcana test --filter route.harbor.round_trip
target/debug/arcana test examples/route/tests/main.arc
```

`--filter PATH` selects a group or case by its exact dot-separated path.
`--list` prints paths without inspecting case payloads.
`-q` or `--quiet` hides passed cases when running or omits the count when
listing.

Passed cases, listed names and summaries go to stdout.
Diagnostics go to stderr.
A false check (`FAIL`), an evaluation error (`ERROR`), an invalid suite
or case (`INVALID`), a missing path or an empty selection returns status 1.
The [runner](../arcana-test/README.md#observation-rules) also stops
excessively deep or large traversals.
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
These commands leave source references unresolved and perform no evaluation.
`inspect` writes plain text to stdout, so you can pipe or redirect the listing.
If the reader closes the pipe early, Arcana still reports any source errors.

| Command | Last stage | Output on success |
| --- | --- | --- |
| `check` | Static analysis | None |
| `inspect tokens` | Parsing | Tokens as the parser reads them |
| `inspect ast` | Parsing | Syntax, grouping and original spellings |
| `inspect bound` | Static analysis | Normalized names and links to declarations |
| `inspect computation` | Lowering | Demands, deferred work and captured locals |

```sh
printf 'x where { x = y, y = 42 }' | target/debug/arcana check -
printf '城市 <= <=猫>' | target/debug/arcana inspect tokens -
target/debug/arcana inspect ast examples/route/main.arc | head
```

Ranges are half-open byte offsets in the original UTF-8 input.
The token example shows how context changes the interpretation of `<=`.

```text
0..6	Identifier	"城市"
7..9	LtEq	"<="
10..16	SourceRef	"<=猫>"
```

The other listings start with the root and give each node a label.
Labels are local to a listing, so use source ranges to compare stages.
The text format can change.

Compare the syntax and bindings of the same expression.

```sh
printf 'x where { x = (001) }' | target/debug/arcana inspect ast -
printf 'x where { x = (001) }' | target/debug/arcana inspect bound -
```

The syntax tree keeps the parentheses as a `Group`.
The range after `@` locates a name or the text inside a source reference.
For escapes and multiline strings, `from` shows the original spelling
after the decoded string.

```text
root n3
n0	0..1	Identifier "x"
n1	15..18	Number "001"
n2	14..19	Group n1
n3	0..21	Where n0 {"x"@10..11 = n2}
```

In Bound IR, expression `e0` refers to binding `b0`.
Its definition points directly to `e1`.

```text
root e2
b0	10..11	Definition "x" = e1
e0	0..1	Reference b0
e1	15..18	Integer "001"
e2	0..21	Where e0 [b0]
```

Use `inspect computation` to see which parts of an expression can run later.

```sh
printf 'f(x) where { x = 000, f = |a| [a, arcanum x] }' | \
  target/debug/arcana inspect computation -
```

```text
root c0
c0	0..46	letrec {l0 = c2 [], l1 = c3 [l0]} in c1 [l1, l0]
c1	0..4	eval c4 save [l0] then Apply [reuse l0]
c2	17..20	return Integer "000"
c3	26..44	return Function [l2] -> c5 [l0]
c4	0..1	force l1
c5	30..44	return List [reuse l2, delay c6 [l0]]
c6	34..43	return Arcanum reuse l0
```

Start at the root `c0`.
Its `letrec` binds locals `l0` and `l1` to the computations for `x` and `f`.
A list of locals after a code label gives its captures.
For example, `c3 [l0]` keeps `x` available to the function.
The call in `c1` saves `l0` for its argument while `c4` demands `f`.
The function body in `c5` reuses the argument handle for the first element
and delays a fresh Arcanum construction for the second.
The order of a capture list has no execution significance.

Nested functions can capture the same large group of locals.
For plans with more than 32 locals, the default output gives the count,
for example `[128 locals]`.
Use `arcana inspect computation --full FILE` to expand every capture plan.
The parameter and operand lists are always shown in full.

The range next to a code label locates the operation.
When an entry or delayed handle originates elsewhere, `origin` gives that
expression's range.
For example, `if true then 007 else 0` produces one integer operation.
Its digits occupy `13..16`, while the root originates at `0..23`.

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

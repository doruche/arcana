# arcana-cli

Run these examples from the workspace root.

```sh
cargo build --locked --bin arcana
target/debug/arcana --help
target/debug/arcana help resolve
```

The `check` and `inspect` subcommands replace the former `--check` and
`--emit` flags.
For local file references, write `<./city.arc>` for a sibling and
`<./geo/city.arc>` for a file in a subdirectory.
The spelling `<geo/city.arc>` selects the dependency named `geo`.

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

`arcana resolve [--from FILE] '<name/path>'` prints one canonical file path.
Quote the reference to keep the shell from interpreting the angle brackets.
By default, resolution begins in the current working directory.
Pass an existing file to `--from` to use its canonical parent directory.
The command checks that the target is a regular file and leaves its contents
unread.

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
| `inspect ir` | Static analysis | Resolved expressions and bindings |

```sh
printf 'x where { x = y, y = 42 }' | target/debug/arcana check -
printf '城市 <= <=猫>' | target/debug/arcana inspect tokens -
printf 'x where { x = 1 }' | target/debug/arcana inspect ir -
```

The token example prints each token's original half-open byte range, kind,
and quoted spelling.

```text
0..6	Identifier	"城市"
7..9	LtEq	"<="
10..16	SourceRef	"<=猫>"
```

The IR example prints the root ID followed by bindings and expressions.

```text
root e2
b0	10..11	"x" Definition { value: e1 }
e0	0..1	Reference(b0)
e1	14..15	Integer("1")
e2	0..17	Where { body: e0, definitions: [b0] }
```

Here `e0` refers to `b0`, whose right-hand side is `e1`.
Each ID is local to this unit.
The inspection formats may change as the toolchain evolves.
The AST display uses `n` IDs for syntax nodes, including grouping nodes.

## Errors

Errors go to stderr.
The exit status is 1 on a command failure and 2 for invalid command usage.
An invalid UTF-8 sequence is reported at its original byte range.
Lexical, syntax and static errors use `input:line:column: error: message`.
[Source coordinates](../arcana-source/README.md#line-and-column-lookup)

Parsing stops at the first error.
With `inspect tokens`, stdout includes all complete tokens read so far.
For example, `[1 2, <a>]` prints tokens through `2`, where the parser expected
a comma or closing bracket.
The other commands leave stdout empty on a frontend error.

After successful parsing, `check` and `inspect ir` report static errors in
source order, with a note on the first occurrence of each duplicate.
For example, checking `|x, x| missing` on standard input produces the
following diagnostics.

```text
<stdin>:1:5: error: duplicate parameter 'x'
<stdin>:1:2: note: first parameter 'x' is here
<stdin>:1:8: error: unbound name 'missing'
```

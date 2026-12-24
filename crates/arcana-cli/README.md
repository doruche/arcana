# arcana-cli

Run `arcana` with a source file or `-` for standard input.
Select exactly one mode.

| Mode | Last stage | Output on success |
| --- | --- | --- |
| `--check` | Static analysis | None |
| `--emit tokens` | Parsing | Tokens as the parser reads them |
| `--emit ast` | Parsing | Syntax tree with source ranges |
| `--emit ir` | Static analysis | Resolved expressions and bindings |

```sh
cargo run --locked --bin arcana -- --help
printf 'x where { x = y, y = 42 }' | cargo run --quiet --locked --bin arcana -- --check -
printf '城市 <= <=猫>' | cargo run --quiet --locked --bin arcana -- --emit tokens -
printf 'x where { x = 1 }' | cargo run --quiet --locked --bin arcana -- --emit ir -
```

## Inspection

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

All modes process just the supplied source unit.
The [Rust library](../arcana/README.md) provides evaluation and on-demand
source reference lookup.

## Errors

Errors go to stderr and cause a nonzero exit status.
An invalid UTF-8 sequence is reported at its original byte range.
Lexical, syntax and static errors use `input:line:column: error: message`.
[Source coordinates](../arcana-source/README.md#line-and-column-lookup)

Parsing stops at the first error.
With `--emit tokens`, stdout includes all complete tokens read so far.
For example, `[1 2, <a>]` prints tokens through `2`, where the parser expected
a comma or closing bracket.
The other modes leave stdout empty on a frontend error.

After successful parsing, `--check` and `--emit ir` report static errors in
source order, with a note on the first occurrence of each duplicate.
For example, checking `|x, x| missing` on standard input produces the
following diagnostics.

```text
<stdin>:1:5: error: duplicate parameter 'x'
<stdin>:1:2: note: first parameter 'x' is here
<stdin>:1:8: error: unbound name 'missing'
```

# arcana-cli

Run `arcana` with a source file or `-` for standard input.
Choose one output with `--emit tokens` or `--emit ast`.

```sh
cargo run --bin arcana -- --version
cargo run --bin arcana -- --help
cargo run --bin arcana -- example.arc --emit ast
printf '城市 <= <=猫>' | cargo run --quiet --bin arcana -- --emit tokens -
```

## Output

The last command prints each token's original half-open byte range, kind, and
quoted spelling.

```text
0..6	Identifier	"城市"
7..9	LtEq	"<="
10..16	SourceRef	"<=猫>"
```

Both outputs use the same parser.
With `--emit ast`, a successful parse prints the complete expression tree,
including operators and byte ranges.
These debug displays may change as the toolchain evolves.

## Errors

The driver stops at the first error and exits with a nonzero status.
With `--emit tokens`, stdout includes all complete tokens read so far.
For example, `[1 2, <a>]` prints tokens through `2`, where the parser expected
a comma or closing bracket.
With `--emit ast`, stdout stays empty on failure.

Lexical and syntax diagnostics use `input:line:column: error: message` on stderr.
For invalid UTF-8 the diagnostic gives the original byte range.
[Source coordinates](../arcana-source/README.md#line-and-column-lookup)

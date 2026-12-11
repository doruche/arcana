# arcana-cli

The `arcana` binary provides command-line tools for inspecting Arcana programs.
Run it from the workspace with Cargo.

```sh
cargo run --bin arcana -- --version
cargo run --bin arcana -- --help
cargo run --bin arcana -- lex --help
cargo run --bin arcana -- lex example.arc
printf '城市 where whereabouts' | cargo run --quiet --bin arcana -- lex -
```

## Lexical inspection

Pass a file path to `arcana lex`, or use `-` to read standard input.
For the pipe above, stdout contains the following tokens.

```text
0..6	Identifier	"城市"
7..12	Where	"where"
13..24	Identifier	"whereabouts"
```

Each line shows the original half-open byte range, the token kind, and the
quoted spelling.
The CLI maintains this display format for interactive inspection.

Scanning diagnostics go to stderr as `input:line:column: error: message`.
For example, the `!` in `城市 ! x` is at line 1, column 4.
[Source coordinates](../arcana-source/README.md#line-and-column-lookup)

An unsupported character produces a diagnostic and scanning continues.
A decoding error reports the invalid byte range and prevents scanning.
The command exits with a nonzero status if it encounters an error.

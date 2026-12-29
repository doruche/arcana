# Scanning and grouping expressions

The [parser](../README.md) requests tokens from the
[lexer](../src/lexer.rs) as it builds a
[syntax tree](../../arcana-syntax/README.md).
It keeps one lookahead slot.
The parser selects its [observer](../src/observer.rs) once before scanning.
With `on_lexeme`, the lexer reports whitespace and comments as it skips them.
Caching a complete token sends its source view to the observer.
A second look at that slot produces no further event.
An ordinary parse skips construction of both token views and trivia slices.

## Resolving `<`

In `a <= <=foo>` the first `<=` is a comparison and the second begins a
source reference whose content is `=foo`.
The [grammar](../../../reference/grammar.md) distinguishes them by the
position of the operand.

The lexer consumes `<` and leaves a pending decision in the slot.
A delimiter check can inspect the slot without resolving it.
When an operand is required, the parser asks the lexer to read through
the first `>`.
When extending a left operand, it asks for a comparison operator, which
includes an adjacent `=` if present.
If the parser expects a field name, neither interpretation applies.
It reports the position of `<` without emitting a token for it.
[Token tests](../tests/tokens.rs)

## Literal spellings

A run of ASCII digits forms a single token and a preceding minus stays
separate.
For strings the lexer retains the original range and passes the decoded
value through lookahead into the AST.
The [string scanner](../src/lexer/string.rs) finds the closing delimiter
of a multiline string first, then checks each line against the resulting
indentation prefix as it decodes the content.
[String rules](../../../reference/lexical.md#string-literals)

## Grouping

The [Pratt parser](../src/parser/expression.rs) keeps an explicit stack
of expressions waiting for a child.
Each frame supplies the child's minimum
[binding power](../src/parser/operator.rs) and records how to resume when
a delimiter or weaker operator ends it.
For instance, in `a + b * c` the multiplication extends `b` before the
addition resumes.
The right operand of a left-associative operator requires a higher binding
power than the operator itself.

Each completed node enters the syntax table after its children.
The parser passes the resulting ID to the enclosing frame.
Both the frame stack and node table live on the heap, so deep inputs
require no recursive descent on the Rust call stack.
[Operator tests](../tests/operators.rs) · [Depth tests](../tests/depth.rs)

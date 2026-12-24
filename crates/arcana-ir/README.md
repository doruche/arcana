# arcana-ir

A `Unit` represents one statically valid source unit.
It owns the expression and binding tables and borrows the original `SourceText`.
It can outlive the syntax tree.
The two representations share their operator enums and the allocations for
decoded strings.

## Reading a unit

Start at `unit.root()` and index the unit with an `ExprId` or `BindingId`.
Each ID belongs to the unit that produced it.
Keep it with that unit, since the same index can mean something different in
another unit or after a source edit.
`expressions()` and `bindings()` enumerate each table once.
Their iteration order has no evaluation semantics.

```rust
use arcana_ir::{BindingKind, ExprId, ExprKind, Unit};

fn definition_value(unit: &Unit<'_>, occurrence: ExprId) -> Option<ExprId> {
    let ExprKind::Reference(binding) = unit[occurrence].kind else {
        return None;
    };
    match unit[binding].kind {
        BindingKind::Definition { value } => Some(value),
        BindingKind::Parameter => None,
    }
}
```

## Invariants

- There is one expression per non-grouping syntax occurrence.
  Grouping affects the tree shape.
  A grouped reference retains the precise range of the identifier.
  All ranges select the original UTF-8 input, including any leading signature
  in the byte offsets.
  Use `unit.text(&expr.range)` to recover a spelling.
- Every reference identifies a parameter or definition in lexical scope.
  Each parameter belongs to one lambda, and each definition belongs to one
  `where`.
  All definitions in a block are mutually visible.
  Following references to their definitions can form cycles.
- Names on bindings, fields and selectors contain NFC text and the original
  name range.
  Compare `name.normalized` for name equality.
  Names are unique within each parameter list, definition block and record.
  Field names and selectors introduce no bindings.
- Lists, fields, arguments, parameters and definitions retain source order.
  Each construction and call has its own expression ID.
  Runtime sharing and Arcanum identity depend on evaluation.
- Integer literals retain all decimal digits.
  Strings contain decoded scalar values.
  Source references retain the exact uninterpreted contents and their range.
  The caller associates a unit with its origin for later target lookup.

[Static semantics](../../reference/static-semantics.md) ·
[Source units](../../reference/source-units.md)

## Constructing a unit

`builder::Builder` is the low-level producer API.
Declare bindings before emitting references to them.
Complete each binding with `bind`, supplying the value expression for a
definition.
`finish` consumes the builder and requires a root and completed declarations.
The producer must uphold the invariants above and use IDs from that builder.
Supplying foreign IDs can cause panics or select unrelated entries.

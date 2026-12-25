# arcana-ir

A `Unit` represents one statically valid source unit.
It owns the expression and binding tables and retains a shared handle to
the original `SourceText`.
It can outlive both the syntax tree and the caller's source handle.
The two representations share their operator enums and the allocations for
decoded strings.

## Reading a unit

Start at `unit.root()` and index the unit with an `ExprId` or `BindingId`.
Each ID belongs to the unit that produced it.
Keep it with that unit, since the same index can mean something different in
another unit or after a source edit.
`expressions()` and `bindings()` enumerate each table once.
Their iteration order has no evaluation semantics.
`binding_position(id)` gives the owning lambda or `where` expression and
the declaration's position in its parameter or definition list.
`captures(expr)` reports whether the expression needs zero, one or several
enclosing lexical bindings, including references inside nested functions.
In the single-binding case it also identifies the declaration.
Even a closed expression can demand a source reference or create a fresh
Arcanum on each evaluation.

```rust
use arcana_ir::{BindingKind, ExprId, ExprKind, Unit};

fn definition_value(unit: &Unit, occurrence: ExprId) -> Option<ExprId> {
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
- For `ExprKind::Integer`, `unit.text(&expr.range)` retrieves every decimal
  digit, including leading zeros.
  Strings contain decoded scalar values.
  For `ExprKind::SourceRef`, `unit.text(&content_range)` retrieves the exact
  uninterpreted contents between the angle brackets.
  The caller associates a unit with its origin for later target lookup.

## Constructing a unit

`builder::Builder` is the low-level producer API.
Declare bindings before emitting references to them.
Complete each binding with `bind`, supplying the value expression for a
definition.
Emit a parent after its structural children, including definition values.
The order of declaration and use is independent of this storage order.

`finish` consumes the builder and checks the structure of the whole unit.
Each expression belongs to the tree rooted at the supplied expression.
Each completed binding belongs to one scope with the correct role.
Names and children must occur in source order inside the enclosing range.
A reference must be inside the scope owning its binding.
These checks follow structural links only, so a recursive binding is valid.
A violation is a producer error and causes a panic.

The producer must use IDs from the current builder and preserve source
correspondence, normalization, uniqueness and nearest-binding resolution.
An in-bounds ID from another unit can select an unrelated entry.

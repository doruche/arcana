# Open questions

These questions concern rules the reference leaves open.

## Value observation

- Which operations in Arcana source let a program inspect an arbitrary
  value's kind, recognize an Arcanum or enumerate a collection?
  The [Rust library](../crates/arcana/README.md) supplies these observations
  to external consumers.
- How are separate occurrences of references to one Arcanum identified when
  their positions in a payload matter?

## Source units

- How should references to units beyond the
  [local filesystem](source-units.md#local-files) be written and resolved?
- What guarantees should different implementations provide if files change
  during an evaluation?
  The current [file loader](../crates/arcana/README.md#entry-points)
  remembers individual requests as they occur.

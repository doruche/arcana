# Loading and sharing source units

An [evaluation](evaluation.md) holds a table of checked units and a heap.
Both `evaluate` and `load` check the whole entry before returning an
evaluation.
Other units enter the table when evaluation reaches a source reference.
[Language rules](../../../reference/source-units.md)

## Resolving a file

The [file loader](../src/units/files.rs) reads the exact contents of the
reference from the referring unit.
It rejects an empty path, a NUL character or a reference without a file
origin at the reference site.
Relative paths start in the canonical directory of the referring file.

The evaluation stores the results of three separate lookups.

| Key | Saved result |
| --- | --- |
| Requested path spelling after joining with the origin | Canonical path or lookup error |
| Canonical path | Checked `UnitId` or a read, decoding or frontend error |
| `UnitId` | Shared root handle in the heap |

The first lookup uses `OsString` to preserve spelling differences.
A request for `a/` must still fail when `a` is a regular file, even after
a successful request for `a`.
The loader checks the requested path before canonicalizing it.
A failed lookup reserves no canonical target.

Two spellings that resolve to the same canonical path share the second
lookup, including a failure to check the target.
A symbolic link can therefore lead to the same unit.
Hard links with distinct canonical paths have separate entries and can
have different directories for relative references.
A spelling first requested later can see a changed filesystem.
[File tests](../tests/units/main.rs)

## Entering a unit

The [unit table](../src/units.rs) pairs each checked IR unit with its
origin and assigns it a `UnitId`.
A `Site` combines this ID with a unit-local expression ID.
When a function demands an argument, its site can lead back to the
caller's unit.

The [heap](../src/heap.rs) registers each root before demanding it,
including the entry.
A reference back to the entry therefore reaches the same cell.
It can observe an already constructed record or encounter an unfinished
computation, following the usual
[cell transitions](evaluation.md#control-and-updates).

Both the file cache and the root cell store failures independently of
the reference that requested the unit.
The [demand path](evaluation.md#failure-context) supplies that location.

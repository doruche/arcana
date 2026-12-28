# Loading and sharing source units

An [evaluation](evaluation.md) holds a table of compiled units and a heap.
All entry points check the entire entry before returning an evaluation.
Other source units enter the table when evaluation reaches a file reference.
[Language rules](../../../reference/source-units.md)

## Resolving a file

`load` uses a file-only [resolver](../../arcana-resolver/README.md).
`load_with` accepts a dependency provider such as
[`Projects`](../../arcana-project/README.md).
`evaluate` starts in memory and has no filesystem origin.
Demanding a reference there fails before any lookup.

`evaluate_with` accepts in-memory source, a base directory and a provider.
It validates and canonicalizes the directory at entry creation.
For dependency lookup, the provider sees the same directory as it would for
a file there, including the configured core project's access to native units.
The entry has no file path and never occupies a key in the file cache.
Its origins and diagnostics still refer to `<memory>`.
[In-memory entry tests](../tests/units/memory.rs)

The [file loader](../src/units/files.rs) passes the canonical directory
of the referring unit and the exact reference contents to the resolver.
The resolver checks explicit file paths directly.
For `<geo/cities.arc>` it asks the provider for the directory bound to
`geo`, then checks the target file.
[Project discovery](../../../docs/projects.md#how-names-are-resolved)
belongs to the provider.

## Native targets

`Dependencies::dependency` returns either `Dependency::Directory` or
`Dependency::Native`.
An embedder forwarding requests to `Projects` must preserve both answers.
`Resolver::resolve` returns `Target::File` or `Target::Native` accordingly.
The latter identifies a fixed function by its exact name in the native
namespace.
The [machine](../src/machine.rs) returns the function directly.
It needs no IR, source buffer, lexical scope or shared root cell.
For example, the core library can pass `<native/type>` to other units.
The application uses the resulting function without resolving a native
reference itself.

## Resolution failures

The first failure location depends on the failed operation.
An invalid reference or missing name points at the expression.
Manifest diagnostics retain the manifest path, byte range and available
source text.
I/O errors retain the requested path.
The loader adds a reference note to failures located outside the caller.
Once file resolution succeeds, the operation awaiting the file's value
keeps the reference site for later loading or evaluation errors.

## Sharing

Each layer remembers results under its own keys.

| Owner | Key | Saved result |
| --- | --- | --- |
| Projects | Directory, declaring manifest or declared target path | Boundary, declarations or dependency root, including failures |
| Resolver | Requested file path spelling | Canonical path or lookup error |
| Unit table | Canonical file path | Compiled `UnitId` or a read, decoding or frontend error |
| Heap | `UnitId` | Shared root handle |

The resolver uses `OsString` to preserve spelling differences.
A request for `a/` must still fail when `a` is a regular file, even after
a successful request for `a`.
The resolver checks the requested path before canonicalizing it.
A failed lookup reserves no canonical target.

Two routes to the same canonical file share one compiled unit.
They can include dependency aliases, file references and symbolic links.
Hard links with distinct canonical paths have separate entries and can
have different origins.
A spelling first requested later can see a changed filesystem.
[File tests](../tests/units/main.rs) · [Project tests](../tests/units/projects.rs)

## Entering a unit

The [unit table](../src/units.rs) assigns each compiled unit a `UnitId`.
Registration parses and checks the source, then
[lowers](../../arcana-computation/docs/lowering.md) the result.
The table retains the origin and Computation IR, including the source buffer.
The syntax tree and Bound IR tables can be dropped.

A `Site` combines the unit ID with a unit-local `SiteId`.
It names an expression in the original source, independently of a `CodeId`.
The cell retains the site of the deferred expression through completion.
An operation reports failures at its own site in the same unit.
A closure runs its body in the defining unit.
A deferred argument keeps its caller's site, so demanding it can lead back
to the caller's source and dependency environment.
Forwarding a local as an operand preserves the existing cell's site.
An alias introduced by `where` gets its own cell at the right-hand side.
[Origin and context tests](../tests/units/context.rs)

The [heap](../src/heap.rs) registers each root before demanding it,
including the entry.
A reference back to a file entry therefore reaches the same cell.
It can observe an already constructed record or encounter an unfinished
computation, following the usual
[cell transitions](evaluation.md#control-and-updates).

Both the file cache and the root cell store failures independently of
the reference that requested the unit.
The [demand path](evaluation.md#failure-context) supplies that location.

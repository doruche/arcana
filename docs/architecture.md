# Toolchain architecture

## Overview

The toolchain can process each source unit independently.
The frontend parses and checks the unit's entire expression.
During evaluation, demand for a source reference can start the same process
for another unit.
A consumer chooses which parts of a value to observe.

The [implementation status](implementation-status.md) describes the pipeline
available today.

## Representations and passes

A pass can read, construct, or transform a representation.
Several passes can operate on the same representation.
When a representation has independent consumers, prefer a separate crate
that defines its types, access APIs, and invariants.
A pass can keep its own temporary structures private.

Consumers use the high-level API to inspect a representation together with
the context needed to interpret it.
Producers can use a lower-level API to build it.
Each producer must uphold the output invariants, including those that Rust
types alone cannot express.
A transformation must also preserve the language behavior it implements.

For example, `arcana-syntax` defines the tree and its source ranges.
`arcana-parser` constructs the tree and ensures that the nodes match the
spelling and grouping of the input.
Consumers can traverse that tree through read-only views without depending
on the parser or pairing nodes with source text themselves.
[Syntax APIs](../crates/arcana-syntax/README.md)

## Source units

Both the syntax tree and the IR preserve the ranges of a source reference
and its contents.
The [library](../crates/arcana/README.md) associates each checked unit with
its origin.
On demand the [file loader](../crates/arcana/src/units/files.rs) resolves a
reference relative to the referring unit.
The [unit table](../crates/arcana/src/units.rs) checks each new source with
the same frontend used for the entry and assigns it a unit ID on success.

Three associations have different roles.

| Key | Result for this evaluation |
| --- | --- |
| Requested path spelling after joining with the origin | Canonical file path or lookup error |
| Canonical file path | Checked unit ID or a read, decoding or frontend error |
| Unit ID | Shared handle to the root computation |

A failed lookup has no canonical target to reserve.
Aliases that resolve to the same canonical path share both the checked
unit and its result.
The heap registers the root handle before demanding it, including for the
entry itself.
A dependency cycle can therefore reach a completed outer value or re-enter
an unfinished cell, just as a recursive lexical binding can.

Tools can also analyze dependencies ahead of evaluation.
The language reference defines when errors discovered during that analysis
can affect an observation.
[Source units](../reference/source-units.md#source-references)

## Frontend

The frontend works from the source text of a single unit.
Parsing produces a syntax tree with source ranges.
Static analysis resolves each identifier expression to a parameter or a
`where` definition, reporting unbound names.
It checks for duplicate bindings within each scope and duplicate fields
within each record literal.
These checks use NFC for name comparison and require no access to the
targets of source references.
[Static semantics](../reference/static-semantics.md)

### From syntax to IR

`arcana-semantics` checks the tree before lowering any expressions.
Entering a lambda or `where` makes the whole set of declarations visible.
The checker reserves binding IDs and records the declaration selected by
each lexical use.
It collects diagnostics across the whole tree even after a failed lookup.

Only a valid tree reaches lowering.
In a second depth-first walk, leaving an expression records its IR ID
in a temporary table keyed by syntax node.
The parent reads these results by child identity.
For example, a conditional reads its condition, consequent and alternative
directly from the corresponding AST views.
An explicit stack lets the walk process deeply nested syntax without one
Rust call per enclosing expression.
The unit owns its tables and shares the original source buffer and line
index with the syntax tree.
Consumers can release the tree and retain several analyzed units, each with
its own source context.

Consider a parameter that shadows a definition.

```arcana
(|x| [x, y])(x) where { y = x, x = 1 }
```

| Use | Binding |
| --- | --- |
| First list element | Parameter `x` |
| Second list element | Definition `y` |
| Call argument | Definition `x` |
| Right-hand side of `y` | Definition `x` |

Each of these uses retains its own source range and directly names a
`BindingId` in the unit.
This makes lexical relationships available without repeating scope lookup.
A `where` definition points to its value expression, including when that
expression refers back to the definition.
This representation accommodates both productive recursion and computations
that will fail if demanded.

Grouping parentheses disappear after parsing has established the tree shape.
The IR keeps the operations whose evaluation can affect observable behavior,
including branches, calls and Arcanum construction.
The [IR contract](../crates/arcana-ir/README.md) describes the guarantees
available to consumers.

### Structural and lexical links

Consider `x where { x = x }`.
The result expression and the right-hand side are distinct children of
the scope, each with its own source range.
Both lexical references identify the same binding.
Following the binding back to its value can repeat indefinitely.

The syntax and IR constructors check the structure of a single tree.
They require a child to exist before its parent and check the ordering of
children and names against source ranges.
The IR builder also checks declaration roles and the enclosing scope of
each reference.
It follows the right-hand side of a definition as a structural child and
checks a reference as a link to a declaration.
This lets recursive programs pass the same checks as other programs.
Finding the nearest declaration with the right normalized name remains
the responsibility of the resolver.

## Execution

The `arcana` crate interprets the checked IR directly.
It pairs each expression ID with its unit ID and uses lexical environments
to map binding IDs to computations.
A lambda retains its definition environment.
Each call supplies argument computations from the caller and establishes
fresh parameter bindings for the body.
A reference to another unit enters its own root environment.

An observation runs an explicit stack machine.
The heap retains the result or failure of a demand across observations.
The [evaluation model](../crates/arcana/docs/evaluation.md) describes the
rules for delaying expressions, updating cells and comparing recursive
collections.

Any future IR transformation must preserve dynamic sharing.
For example, sharing a function definition permits independently evaluating
two calls to it.
Sharing the two results can merge two fresh Arcanum identities.
Duplicating a shared record can also change behavior when its fields retain
deferred constructions.
[Demand and sharing](../reference/dynamic-semantics.md#demand-and-sharing) ·
[Source unit sharing](../reference/source-units.md#identity-and-sharing)

## Evaluation and consumers

The consumer chooses an entry and requests observations of existing values.
The library provides one `Evaluation` per entry, opaque `Value` handles and
retained one-layer `View` results.
The language program composes computations and invokes functions.
The consumer chooses how far to follow the returned handles and when to stop.

Consider a consumer inspecting this record.

```arcana
{ answer: 42, other: x } where { x = x }
```

Observing the root yields the two names and their associated handles.
The consumer can request `other`, receive a cyclic-demand error and then
use the retained record to read `answer` as `42`.
The [route example](../crates/arcana/examples/route.rs) uses the same
interface to follow cyclic references between Arcanums.

## Driver

The driver coordinates the work needed for a requested output.
For example, syntax inspection ends after parsing the selected unit.
Checking and IR inspection both require successful static analysis.
The library checks a complete entry before returning an evaluation.
Later observations can request additional units through the loader.

## Shared infrastructure

Tokens and expressions carry half-open byte ranges in the original input,
including any leading UTF-8 signature.
Token and expression views expose spellings borrowed from that source unit.
[Source coordinates](../crates/arcana-source/README.md)

A source diagnostic supplies a message and a primary byte range.
Related notes can identify other locations in the same unit.
The CLI provides the input name and available source text to the diagnostic
formatter, then writes the result to stderr.
The formatter uses line and column positions when available and falls back to
byte ranges for decoding failures.
The library retains the underlying diagnostics with their unit's path and
source text when available.
Its errors also distinguish file operations and foreign handles, which
have no source range.
The library keeps
[demand context](../crates/arcana/docs/evaluation.md#failure-context)
separate from the original failure.
For example, two references to a missing file share the same I/O error and
each has a note at its own reference site.
[Diagnostic display](../crates/arcana-diagnostics/README.md)

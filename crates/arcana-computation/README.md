# arcana-computation

Computation IR describes how to establish one outer value in Arcana.
[`lower`] takes a checked [`arcana_bound::Unit`] (Bound IR) and returns a
[`Unit`] that can outlive its input.
It performs no evaluation or file lookup.

A source reference in an unused branch stays unresolved.
A recursive binding can have a finite representation even if demanding it
would never produce a value.

## Reading code

Start at the [`Template`] returned by [`Unit::root`].
Index the unit with its [`CodeId`] to read a [`Computation`], or with its
origin [`SiteId`] to read the original [`SourceSite`].
Each computation pairs an [`Action`] with the site of its operation.
Consider the call in `|f, x| f(x)`.

```rust
use arcana_computation::{Action, Continuation, Form, Operand, lower};
use arcana_parser::Parser;
use arcana_semantics::analyze;
use arcana_source::SourceText;

let source = SourceText::new("|f, x| f(x)");
let ast = Parser::new(&source).parse().unwrap();
let code = lower(&analyze(&ast).unwrap());
let Action::Return(Form::Function(lambda)) = &code[code.root().code].action
else { panic!() };
let [f, x] = [lambda.parameters[0], lambda.parameters[1]];
assert!(code.captures(lambda.captures).next().is_none());

let Action::Eval { first, save, then: Continuation::Apply(args) } =
    &code[lambda.body].action else { panic!() };
assert!(matches!(code[*first].action, Action::Force(name) if name == f));
assert!(code.captures(*save).eq([x]));
assert!(matches!(args.operands()[0], Operand::Reuse(name) if name == x));
```

The function needs no outer bindings when constructed.
On application its body demands `f` and saves the handle for `x`.
If the callee accepts one argument, the call passes that handle along.
This result can depend on `f` without ever demanding `x`.

## Boundaries

| Operation | Meaning |
| --- | --- |
| `Return(form)` | Construct a value, leaving members, payloads and function bodies deferred. |
| `Force(local)` | Demand the computation bound to a lexical name. |
| `Load` | Resolve a reference in this source unit when execution reaches it. |
| `LetRec` | Bind a group of mutually visible computations before entering the body. |
| `Eval` | Demand the first input and resume a [`Continuation`] only on success. |

Each [`Operand`] specifies how to obtain a handle.
`Reuse` forwards the existing handle, including its source origin.
`Delay` instantiates a fresh shared computation from a [`Template`].
A definition always has its own template, even in `a where { a = b, b = a }`.
Both aliases need a place to record a pending demand or a failure.

When an `if` tests a literal Boolean, lowering emits only the selected arm.
Static analysis has already checked both arms.
For example, `[x, if true then x else null]` forwards the handle for `x`
once and creates a separate delayed computation for the conditional.
Its code forces `x`, and the unused branch contributes no inputs.

A code entry can execute many times.
Sharing a result belongs to a dynamic computation.
Two invocations of `|| arcanum 0` create different identities even though
they run the same code with the same empty environment.

## Invariants

- Code and site IDs, [`Local`] names and [`Capture`] plans belong to one unit.
  Keep each with its originating unit.
  The order of [`Unit::computations`] has no execution semantics.
  From the root template each code entry occurs once in the structural
  tree.
  References to locals can form cycles through recursive definitions.
- Each group introduces fresh locals in declaration order after all its
  enclosing declarations.
  Parameters receive their handles at application.
  A recursive group reserves every handle before capturing any right-hand
  side, then projects the same extended environment for the body.
  Entering the body introduces no sharing point.
- [`Unit::captures`] enumerates each required local once, including reads
  in nested code.
  A closure excludes its parameters.
  A saved continuation excludes reads confined to its first input.
  The plan includes all alternatives that might be taken.
  Enumerating it demands no value.
- Source ranges select bytes in the original UTF-8 text.
  Use [`Unit::text`] to recover decimal digits or source reference contents.
  Strings are decoded and field names are normalized to NFC.
  Forwarding an operand needs no separate code entry for that reference.

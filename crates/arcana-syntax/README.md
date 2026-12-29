# arcana-syntax

This crate defines the syntax of a single source unit.
`arcana-parser` builds the tree and reports tokens as it reads them.
`UnaryOp` and `BinaryOp` name the operations shared by syntax and Bound IR.
The parser decides grouping and distinguishes prefix negation from binary
subtraction even though both use the same token.

The `identifier` module exposes word classification, identifier validation
and NFC normalization for the lexer, name resolution and dependency lookup.
Reading a syntax tree still yields the original spellings.

## Reading syntax

An `ast::Ast` owns the tree and shares the original `SourceText` buffer.
The caller can release its source handle after parsing.
`ast.source()` returns the whole source, including leading and trailing trivia.
`ast.root()` returns a read-only `Expr` covering the expression itself.

Use `kind()`, `range()`, and `text()` on an expression or token.
The text borrows the original spelling, including delimiters and escapes.
Byte ranges include any leading UTF-8 signature in their coordinate system.

`ExprKind` provides child views tied to the same tree.
Lists, call arguments, fields, parameters, and definitions supply exact-size
iterators that create views on demand in source order.
Calling `kind()` again starts a fresh traversal.

`ast.walk()` visits the entire expression depth first without recursion.
It yields `Event::Enter(expr)` before visiting an expression's children and
`Event::Exit(expr)` after them.
Child expressions appear in source order.
For example, the body of a `where` appears before its definition values.
Declarations and field names are available on the enclosing expression.

Use `ast.expr_map(initial)` to associate a value with each expression
occurrence for the lifetime of a pass.
Index the map with an expression view.
Views obtained by different traversals of the same tree address the same
slots, even when several expressions have identical spellings.
The map rejects views from another tree.

```rust
use arcana_syntax::ast::{Ast, ExprKind};

fn inspect(ast: &Ast) {
    if let ExprKind::Record(fields) = ast.root().kind() {
        for field in fields {
            println!("{} = {}", field.name().text(), field.value().text());
        }
    }
}
```

An `ExprKind::String` holds the decoded value in an `Arc<str>`.
Reading it shares the allocation and leaves the original spelling accessible
through `Expr::text()`.
An `Identifier` preserves each occurrence of a name before normalization.
A `SourceRef` exposes both the full spelling and the exact interior through
`content()` and `content_range()`.
A `Token` borrows its spelling directly and can outlive the observer call.
A `Lexeme` is a token, a run of whitespace or a line comment.
It exposes the same `text()` and `range()` views.
The tree retains the source without storing a list of lexemes.

## Constructing syntax

The public `token::storage` and `ast::storage` modules provide low-level types
for producers.
Use `token::storage::Token::view` to present a complete token to an observer.
Push child expressions into an `ast::storage::Tree` before their parent and
use the returned IDs for the parent's child links.
Pass the source, finished tree and root ID to `Ast::from_storage`.
The flat storage keeps formatting and destruction independent of syntax depth.
The IDs are local to one tree and private to the construction interface.

`Ast::from_storage` checks that the nodes form one tree.
It checks that each expression and name has a nonempty UTF-8 range and that
the parts of a node follow source order inside the parent.
Source reference contents may be empty.
Invalid structure is a producer error and causes a panic during construction.

The producer must still use IDs from the same tree and match all nodes,
spellings, decoded values and grouping to the supplied source.
An in-bounds ID from another tree can select an unrelated node.

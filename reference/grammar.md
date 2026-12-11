# Grammar

## Source units and delimited expressions

A source unit consists of exactly one expression.

The following grammar fragments describe delimited forms.
Quoted text denotes source tokens, juxtaposition denotes sequence, brackets
denote an optional part, and braces denote repetition.
`Members(X)` denotes a nonempty comma-separated sequence of X with an optional
trailing comma.
`Expression` includes the forms in this chapter, subject to the grouping rules
below.

```ebnf
SourceUnit      = Expression
Members(X)      = X { "," X } [ "," ]

Group           = "(" Expression ")"
Record          = "{" [ Members(Field) ] "}"
Field           = Identifier ":" Expression
List            = "[" [ Members(Expression) ] "]"
Call            = Expression "(" [ Members(Expression) ] ")"

Scope           = Expression "where" DefinitionBlock
DefinitionBlock = "{" Members(Definition) "}"
Definition      = Identifier "=" Expression
```

Literals and identifiers are expressions.
Whether a `where` definition block may be empty remains open.
[Scope and names](open-questions.md#scope-and-names)

## Operators

The table runs from tightest to loosest binding.
Operators in a row have equal precedence.

| Forms | Grouping |
| --- | --- |
| Call `f(x)` | Postfix, left to right |
| `arcanum`, `decipher`, unary `-` | Prefix |
| `*`, `/`, `%` | Left |
| Binary `+`, `-` | Left |
| `<`, `<=`, `>`, `>=` | Non-associative |
| `==`, `!=` | Non-associative |
| `not` | Prefix |
| `and` | Left |
| `or` | Left |
| `where` | Left |

For example, `arcanum f(x) + y` groups as `(arcanum (f(x))) + y`, and
`not a == b and c` groups as `(not (a == b)) and c`.
A second unparenthesized comparison in the comparison group is invalid,
including mixed chains such as `a < b <= c`.
The same rule applies independently to the equality group.
Thus `a < b == c` groups as `(a < b) == c`.

Chained scopes nest.
In `x where { x = y } where { y = 1 }`, the second block encloses the entire
first scope.

The syntax for field access, indexing, and source references remains open.
[Access and source reference syntax](open-questions.md#access-and-source-reference-syntax)

## Lambdas and conditionals

A lambda has the form `|parameters| body`, with comma-separated identifiers and
an optional trailing comma.
A zero-parameter lambda has the form `|| body`.
Application uses parentheses even for zero arguments, as in `f()`.

A conditional has the form `if condition then consequent else alternative`.
Both branches are required.
The condition, branches, and lambda body admit expressions.
A trailing unparenthesized `where` binds around the entire lambda or
conditional.
Parenthesize a scope intended to belong to the body or a branch.

| Source | Grouping |
| --- | --- |
| `\|x\| x + k where { k = 1 }` | `(\|x\| x + k) where { k = 1 }` |
| `if p then a else b where { p = true }` | `(if p then a else b) where { p = true }` |

In `if p then a else (b where { x = 1 })`, only the alternative lies within the
scope of `x`.

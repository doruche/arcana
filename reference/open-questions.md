# Open questions

These questions concern rules the reference leaves open.
The examples illustrate the choices under consideration.

## Lexical structure

### Names, literals, and comments

- Which characters may begin or continue an identifier?
  Which words are reserved, and may a record use those words as field names?
- Which numeric literal forms are valid, including fractional and exponent
  forms?
  Which escapes, if any, can a string contain?
  Can a string span a newline?
- How are comments delimited, and where may they appear between tokens?

### Lambda delimiters

- The zero-parameter spelling is `||`.
  May whitespace or a comment separate the two bars?

## Grammar and scope

### Access and source reference syntax

- Should `r.name` and `xs[i]` denote field access and indexing?
  The proposed grouping places both in the same left-associative group as calls.
- Should `<./world.arc>` denote a source reference?
  Which paths are valid inside the delimiters, and how is a reference
  distinguished from comparison operators?

### Scope and names

- Is `x where {}` grammatical?
- How should duplicate definitions such as `x where { x = 1, x = 2 }` be
  diagnosed?
  How do nested scopes and lambda parameters resolve a repeated name?

## Values and evaluation

### Primitive operations

- What numeric kinds, ranges, and special values exist?
  What are the results or errors for division, remainder, overflow, and equality
  of special values?
- Which operand kinds do arithmetic, ordering, Boolean operations, and
  conditionals accept?
  Which conversions, if any, do they perform?

### Collections

- Can a record contain duplicate field names?
  Does field order affect enumeration or equality?
- Does field access on an Arcanum inspect its payload implicitly?
  How does access to an absent record field behave?
- Which index values are valid for lists, and what happens outside the bounds?

### Structural equality

- If a structural comparison must compare a number with a Boolean, does it
  return false or report an error?
  For example, consider `[1] == [true]`.
- Which order of observations, if any, is guaranteed when differences and errors
  occur in different record fields?

### Function application

- What happens when a call supplies fewer or more arguments than there are
  parameters?
  Does supplying fewer arguments produce a partial application?

### Value observation

- How does a program inspect a value's kind, recognize an Arcanum, or enumerate
  a collection?
  Which of these operations demand any part of a field, element, or payload?
- How are separate occurrences of references to one Arcanum identified when
  their positions in a payload matter?

### Errors and demand

- If an operation demands multiple failing computations, which error is
  observable?
  What information accompanies a cyclic-demand error?

### Source unit identity

- How are relative paths resolved, and when do two references designate the same
  source unit?
  Do file extensions or package boundaries affect that decision?
- Where does sharing of a unit's result begin and end?
  How do cyclic source dependencies interact with productive recursion, and what
  happens when a referenced unit is missing?

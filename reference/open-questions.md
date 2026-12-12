# Open questions

These questions concern rules the reference leaves open.
The examples illustrate the choices under consideration.

## Lexical structure

### Names, literals, and comments

- Which numeric literal forms are valid, including fractional and exponent
  forms?
  Which escapes, if any, can a string contain?
  Can a string span a newline?
- How are comments delimited, and where may they appear between tokens?

## Grammar and scope

### Scope and names

- Does an unbound name invalidate the entire source unit, or does it produce
  an error only when its value is demanded?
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

## Source units

### Source unit identity

- Which reference contents identify local paths or other kinds of units?
- How are relative paths resolved, and when do two references designate the same
  source unit?
  Do file extensions or package boundaries affect that decision?
- What determines the boundaries of an evaluation context for sharing a
  unit's result?
- How do cyclic source dependencies interact with productive recursion?
- What happens when a demanded reference has invalid contents or its target
  is missing?

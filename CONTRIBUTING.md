# Contributing to Arcana

## Commits

Use [Conventional Commits](https://www.conventionalcommits.org/en/v1.0.0/).
Start the subject with a type, an optional scope in parentheses, a colon and a
space, followed by a short description of the change.
Use `feat` for features and `fix` for bug fixes.
Other common types include `docs`, `test`, and `refactor`.

```text
docs: describe the commit format
docs(reference): clarify the scope of a where expression
feat(parser): accept trailing commas in lists
```

Mark a breaking change with `!` immediately before the colon or with a
`BREAKING CHANGE:` footer explaining the incompatibility.

## Documentation

Each crate has a README at its root.
Keep documentation specific to that crate alongside it, using a crate-local
`docs/` directory when a topic needs its own page.
Use the repository's `docs/` directory for architecture, cross-crate behavior,
and other project-wide topics.

## Markdown

Start each sentence in prose on a new line.
Aim for 80 columns, wrapping longer sentences at natural breaks.
Tables, links, and code examples may exceed 80 columns.

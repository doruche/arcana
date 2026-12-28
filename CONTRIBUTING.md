# Contributing to Arcana

## Pull requests and issues

Work on a branch and open a pull request against `main`.
Direct pushes to `main` are disabled.
Explain why the change is useful and how you [tested it](docs/testing.md).
For design changes, record the alternatives you considered, the evidence
behind your choice and any remaining trade-offs in the pull request.
Resolve review conversations and wait for the Linux and macOS checks to pass
before merging.

Use [issues](https://github.com/doruche/arcana/issues) for problems that
need discussion, span several pull requests or warrant follow-up.
Link related issues from the pull request.
A self-contained change can go straight to a pull request.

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

Describe the current system and the reasoning a reader needs to understand
its design without looking up past discussions.
Keep experiments and historical measurements in the relevant issue or
pull request.

The [language reference](reference/README.md) defines observable behavior.
When resolving an open question, update its chapter, remove the question
and add or revise the corresponding conformance examples.

Keep workspace navigation and cross-crate behavior in
[the implementation docs](docs/README.md).
Use each crate's README for its purpose, usage and public guarantees.
Move implementation details into that crate's `docs/` when they need a
separate page.
Document individual API contracts and examples on the Rust items.

Library READMEs also serve as Rustdoc crate pages.
Keep repository-relative links in the implementation docs, since those
paths do not exist in generated Rustdoc.

## Markdown

Start each sentence in prose on a new line.
Aim for 80 columns, wrapping longer sentences at natural breaks.
Tables, links, and code examples may exceed 80 columns.

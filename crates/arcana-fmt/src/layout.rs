//! A group fits on one line or breaks at its own optional lines.
//! Both measurement and rendering traverse a flat instruction buffer once.

use unicode_width::UnicodeWidthStr;

use crate::FormatOptions;

pub(super) enum Item<'a> {
    Text(&'a str),
    Begin,
    /// Move a value to a fresh line only if it fits there as a whole.
    Continue {
        indent: bool,
    },
    End,
    Indent,
    Dedent,
    Line(&'static str),
    Hard,
    Force,
    TrailingComma,
}

#[derive(Default)]
pub(super) struct Document<'a> {
    items: Vec<Item<'a>>,
}

impl<'a> Document<'a> {
    pub(super) fn push(&mut self, item: Item<'a>) {
        self.items.push(item);
    }

    // In reverse order we can reserve space for punctuation immediately
    // after a group, including a comma added only when its parent breaks.
    fn widths(&self) -> Vec<usize> {
        let mut widths = Vec::new();
        let mut stack = Vec::new();
        let mut flat: usize = 0;
        let mut suffix = 0;
        for item in self.items.iter().rev() {
            match *item {
                Item::End => {
                    stack.push((flat, suffix));
                    flat = 0;
                },
                Item::Begin | Item::Continue { .. } => {
                    let (outer, after) = stack.pop().unwrap();
                    widths.push(flat.saturating_add(after));
                    flat = flat.saturating_add(outer);
                    suffix = 0;
                },
                Item::Text(text) => {
                    flat = if text.contains(['\r', '\n']) {
                        usize::MAX
                    } else {
                        flat.saturating_add(text.width())
                    };
                    suffix = match text {
                        "," => 1,
                        ")" | "]" | "}" => suffix + 1,
                        _ => 0,
                    };
                },
                Item::Hard => {
                    flat = usize::MAX;
                    suffix = 0;
                },
                Item::Force => flat = usize::MAX,
                Item::Line(space) => {
                    flat = flat.saturating_add(space.len());
                    suffix = 0;
                },
                Item::TrailingComma => suffix = 1,
                Item::Indent | Item::Dedent => {},
            }
        }
        widths
    }

    pub(super) fn render(self, options: &FormatOptions, signature: &str, newline: &str) -> String {
        let mut widths = self.widths();
        let width = usize::from(options.line_width.get());
        let step = usize::from(options.indent_width.get());
        // Even a very wide project setting should not turn a few hundred
        // nested lists into megabytes of indentation.
        let indentation = |depth: usize| (depth * step).min(width).min(256);
        let mut output = String::from(signature);
        let mut groups = Vec::new();
        // A legal identifier can have zero display width, so column zero
        // alone cannot tell us whether the line still needs indentation.
        let mut column: Option<usize> = None;
        let mut depth = 0;
        for item in self.items {
            let indent = indentation(depth);
            let broken = groups.last().is_some_and(|&(broken, _)| broken);
            let text = match item {
                Item::Begin | Item::Continue { .. } => {
                    let start = column.unwrap_or(indent);
                    let length = widths.pop().unwrap();
                    let mut split = length > width.saturating_sub(start);
                    let saved = depth;
                    if let Item::Continue { indent: extra } = item {
                        let next = depth + usize::from(extra);
                        // The first space becomes a newline. Longer values
                        // stay attached and choose their own break points.
                        split &=
                            length.saturating_sub(1) <= width.saturating_sub(indentation(next));
                        if split {
                            depth = next;
                        }
                    }
                    groups.push((split, saved));
                    continue;
                },
                Item::End => {
                    depth = groups.pop().unwrap().1;
                    continue;
                },
                Item::Indent => {
                    depth += 1;
                    continue;
                },
                Item::Dedent => {
                    depth -= 1;
                    continue;
                },
                Item::Line(flat) if !broken => flat,
                Item::Hard | Item::Line(_) => {
                    output.push_str(newline);
                    column = None;
                    continue;
                },
                Item::TrailingComma if broken => ",",
                Item::Force | Item::TrailingComma => continue,
                Item::Text(text) => text,
            };
            if text.is_empty() {
                continue;
            }
            let position = column.get_or_insert_with(|| {
                output.extend(std::iter::repeat_n(' ', indent));
                indent
            });
            output.push_str(text);
            if let Some((_, last)) = text.rsplit_once(['\r', '\n']) {
                *position = last.width();
            } else {
                *position += text.width();
            }
        }
        output
    }
}

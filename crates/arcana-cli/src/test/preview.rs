//! Optional failure information. Keep one bounded preview per case, including
//! all details, and never open an Arcanum just to describe it.

use std::collections::{HashMap, HashSet};
use std::io::{self, Write};

use arcana::{CollectionId, Evaluation, Handle, Identity, View};
use unicode_width::UnicodeWidthStr;

use crate::ui::{ACCENT, ERROR, SUCCESS};

const MAX_MEMBERS: usize = 8;
const MAX_DEPTH: usize = 4;
const MAX_CHARS: usize = 96;

pub(super) fn write(
    out: &mut impl Write,
    eval: &mut Evaluation,
    message: Option<Handle>,
    details: Option<Handle>,
) -> io::Result<()> {
    let mut preview = Preview {
        eval,
        nodes: 64,
        work: 8192,
        active: HashSet::new(),
        identities: HashMap::new(),
    };
    let mut rows = Vec::new();
    if let Some(message) = message {
        rows.push(("message".to_owned(), preview.value(message, 0)));
    }
    if let Some(details) = details {
        match preview.observe(details) {
            Ok(View::Record(fields)) if !fields.is_empty() => {
                for (name, handle) in fields.iter().take(MAX_MEMBERS) {
                    rows.push((shorten(name), preview.value(handle, 0)));
                }
                if fields.len() > MAX_MEMBERS {
                    rows.push(("…".to_owned(), String::new()));
                }
            },
            Ok(view) => rows.push(("details".to_owned(), preview.render(view, 0))),
            Err(note) => rows.push(("details".to_owned(), note)),
        }
    }
    let width = rows
        .iter()
        .map(|(name, _)| name.width())
        .max()
        .unwrap_or(0)
        .clamp(9, 24);
    for (name, value) in rows {
        let style = match name.as_str() {
            "actual" => ERROR,
            "expected" => SUCCESS,
            _ => ACCENT,
        };
        write!(out, "  {style}{name}{style:#}")?;
        if !value.is_empty() {
            let spaces = width.saturating_sub(name.width()) + 1;
            write!(out, "{:spaces$}{value}", "")?;
        }
        writeln!(out)?;
    }
    Ok(())
}

fn shorten(text: &str) -> String {
    let mut chars = text.chars();
    let mut result: String = chars.by_ref().take(MAX_CHARS).collect();
    if chars.next().is_some() {
        result.push('…');
    }
    result
}

struct Preview<'a> {
    eval: &'a mut Evaluation,
    nodes: usize,
    work: usize,
    active: HashSet<CollectionId>,
    identities: HashMap<Identity, usize>,
}

impl Preview<'_> {
    fn observe(&mut self, handle: Handle) -> Result<View, String> {
        if self.nodes == 0 {
            return Err("…".into());
        }
        self.nodes -= 1;
        // Reserve work for other fields if this one diverges or attempts
        // an expensive operation solely for display.
        let allowance = self.work.min(1024);
        let mut remaining = allowance;
        let result = self.eval.observe_with_budget(handle, &mut remaining);
        self.work -= allowance - remaining;
        match result {
            Ok(Some(view)) => Ok(view),
            Ok(None) => Err("<step limit>".into()),
            Err(error) => Err(format!("<error: {:?}>", error.kind())),
        }
    }

    fn value(&mut self, handle: Handle, depth: usize) -> String {
        if depth >= MAX_DEPTH {
            return "…".into();
        }
        match self.observe(handle) {
            Ok(view) => self.render(view, depth),
            Err(note) => note,
        }
    }

    fn render(&mut self, view: View, depth: usize) -> String {
        match view {
            View::Null => "null".into(),
            View::Boolean(b) => b.to_string(),
            View::Number(n) => {
                if n.numerator().bits() + n.denominator().bits() > 512 {
                    "<large number>".into()
                } else {
                    n.to_string()
                }
            },
            View::String(s) => format!("{:?}", shorten(&s)),
            View::Function => "<function>".into(),
            View::Arcanum(a) => {
                let next = self.identities.len() + 1;
                let id = self.identities.entry(a.identity()).or_insert(next);
                format!("<Arcanum #{id}>")
            },
            View::List(items) => {
                let members = items.iter().map(|v| (None, v));
                format!("[{}]", self.members(items.id(), members, depth))
            },
            View::Record(fields) => {
                let members = fields.iter().map(|(name, v)| (Some(name), v));
                format!("{{{}}}", self.members(fields.id(), members, depth))
            },
        }
    }

    fn members<'a>(
        &mut self,
        id: CollectionId,
        members: impl Iterator<Item = (Option<&'a str>, Handle)>,
        depth: usize,
    ) -> String {
        if !self.active.insert(id) {
            return "<cycle>".into();
        }
        let mut parts = Vec::new();
        for (name, handle) in members {
            if parts.len() == MAX_MEMBERS || self.nodes == 0 {
                parts.push("…".into());
                break;
            }
            let text = self.value(handle, depth + 1);
            parts.push(match name {
                Some(name) => format!("{}: {text}", shorten(name)),
                None => text,
            });
        }
        self.active.remove(&id);
        parts.join(", ")
    }
}

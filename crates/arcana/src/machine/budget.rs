//! Budgeted observations can stop before a single transition does a large
//! amount of work. These estimates use existing lengths without traversing
//! values, forcing a member, constructing a buffer or inspecting digits.

use super::{Action, Continuation, Control, Data, Form, Frame, Pending, Units};

// One step covers a small batch. These weights are heuristics for
// optional work, independent of the collector's scheduling heuristics.
const MEMBERS: usize = 8;
const BYTES: usize = 256;

fn arithmetic(bytes: usize) -> usize {
    // Both parsing and exact arithmetic can be superlinear.
    let blocks = bytes / BYTES;
    blocks.saturating_mul(blocks)
}

fn extra(units: &Units, next: &Control, pending: Option<&Pending>) -> usize {
    match next {
        Control::Demand(_) => 0,
        Control::Eval(unit, id, _) => {
            let code = &units[*unit][*id];
            let extra = match &code.action {
                Action::Return(Form::List(items)) => items.len() / MEMBERS,
                Action::Return(Form::Record(fields)) => fields.len() / MEMBERS,
                Action::LetRec { definitions, .. } => definitions.len() / MEMBERS,
                Action::Return(Form::Integer(digits)) => arithmetic(digits.len()),
                _ => 0,
            };
            extra.saturating_add(code.capture_count() / MEMBERS)
        },
        Control::Return(data) => match (pending, data) {
            (Some(Pending::Continue(_, _, Continuation::Apply(args))), Data::Function(_)) => {
                // Each suspended argument saves its own set of locals.
                args.operands().len().saturating_add(args.capture_count()) / MEMBERS
            },
            (Some(Pending::Native(_, step)), Data::String(s)) => step.string_work(s.len()) / BYTES,
            (Some(Pending::CompareRight(_, Data::Record(a))), Data::Record(b))
                if a.len() == b.len() =>
            {
                a.len() / MEMBERS
            },
            (Some(Pending::CompareRight(_, Data::String(a))), Data::String(b))
                if a.len() == b.len() =>
            {
                a.len() / BYTES
            },
            (Some(Pending::Arithmetic(_, _, a) | Pending::Order(_, _, a)), Data::Number(b)) => {
                arithmetic(a.storage_bytes().saturating_add(b.storage_bytes()))
            },
            (Some(Pending::Continue(_, _, Continuation::Negate)), Data::Number(n)) => {
                n.storage_bytes() / BYTES
            },
            (Some(Pending::Index(_, _)), Data::Number(n)) => n.storage_bytes() / BYTES,
            _ => 0,
        },
    }
}

pub(super) fn spend(
    remaining: &mut usize,
    units: &Units,
    next: &Control,
    frame: Option<&Frame>,
) -> bool {
    let cost = extra(units, next, frame.map(|f| &f.pending)).saturating_add(1);
    let fits = *remaining >= cost;
    *remaining = remaining.saturating_sub(cost);
    fits
}

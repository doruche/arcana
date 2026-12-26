//! A lexical traversal gives each piece of code a contiguous interval of
//! declarations and reads. Keep the previous occurrence of the same local
//! at each read. Only its first read in the interval can point outside,
//! and it does so exactly when the local was declared outside.
//!
//! Nested functions can all use the same large set of outer variables.
//! Store a start and a count per plan instead of duplicating that set.

use super::{Action, Continuation, Form, Local, Operand};

/// An environment projection. Use [`super::Unit::captures`] to read it.
#[derive(Clone, Copy, Debug)]
pub struct Capture {
    start: usize,
    count: usize,
}

impl Capture {
    /// How many distinct locals the plan requires.
    pub fn len(self) -> usize {
        self.count
    }

    pub fn is_empty(self) -> bool {
        self.count == 0
    }
}

// Precompute the total over the direct templates. A budgeted observer
// need not walk a wide definition, argument or member list to estimate it.
pub(super) fn templates(action: &Action) -> usize {
    let operand = |op: &Operand| match op {
        Operand::Reuse(_) => 0,
        Operand::Delay(template) => template.captures.len(),
    };
    match action {
        Action::Return(form) => match form {
            Form::List(items) => items.iter().map(operand).sum(),
            Form::Record(fields) => fields.iter().map(|(_, op)| operand(op)).sum(),
            Form::Function { body, .. } => body.captures.len(),
            Form::Arcanum(value) => operand(value),
            Form::Null | Form::Boolean(_) | Form::String(_) | Form::Integer => 0,
        },
        Action::LetRec { definitions, body } => {
            definitions
                .iter()
                .map(|(_, rhs)| rhs.captures.len())
                .sum::<usize>()
                + body.captures.len()
        },
        Action::Eval {
            then: Continuation::Apply(args),
            ..
        } => args.iter().map(operand).sum(),
        Action::Load { .. } | Action::Force(_) | Action::Eval { .. } => 0,
    }
}

struct Event {
    local: Local,
    previous: usize,
    minimum: usize,
}

pub(super) struct Builder {
    events: Vec<Event>,
    last: Vec<usize>,
    counts: Vec<usize>,
}

impl Builder {
    pub fn new(limit: usize) -> Self {
        Self {
            events: Vec::new(),
            last: Vec::new(),
            counts: vec![0; limit],
        }
    }

    pub fn position(&self) -> usize {
        self.events.len()
    }

    pub fn declare(&mut self) -> Local {
        let local = Local(self.last.len());
        self.last.push(self.position());
        self.push(local, self.position());
        local
    }

    pub fn read(&mut self, local: Local) {
        let position = self.position();
        let previous = std::mem::replace(&mut self.last[local.0], position);
        self.push(local, previous);
    }

    fn push(&mut self, local: Local, previous: usize) {
        self.events.push(Event {
            local,
            previous,
            minimum: previous,
        });
        // Fenwick tree of predecessor frequencies, discarded after lowering.
        // Count declarations as their own predecessors.
        let mut i = previous;
        while i < self.counts.len() {
            self.counts[i] += 1;
            i |= i + 1;
        }
    }

    pub fn plan(&self, start: usize) -> Capture {
        // Exactly 'start' events before the interval have a predecessor
        // before 'start'. The others counted by this prefix are free reads.
        let mut total = 0;
        let mut i = start;
        while i != 0 {
            total += self.counts[i - 1];
            i &= i - 1;
        }
        Capture {
            start,
            count: total - start,
        }
    }

    pub fn finish(mut self) -> Uses {
        // The dual index stores the minimum predecessor of each forward
        // block [i, i | (i+1)). Its children have already been processed.
        for i in (0..self.events.len()).rev() {
            let parent = i & (i + 1);
            if parent > 0 {
                let min = self.events[i].minimum;
                let block = &mut self.events[parent - 1];
                block.minimum = block.minimum.min(min);
            }
        }
        Uses {
            events: self.events,
        }
    }
}

pub(super) struct Uses {
    events: Vec<Event>,
}

impl Uses {
    pub fn captures(&self, plan: Capture) -> impl ExactSizeIterator<Item = Local> + '_ {
        Locals {
            events: &self.events,
            start: plan.start,
            cursor: plan.start,
            remaining: plan.count,
        }
    }
}

struct Locals<'a> {
    events: &'a [Event],
    start: usize,
    cursor: usize,
    remaining: usize,
}

impl Iterator for Locals<'_> {
    type Item = Local;

    fn next(&mut self) -> Option<Local> {
        if self.remaining == 0 {
            return None;
        }
        loop {
            let event = &self.events[self.cursor];
            if event.minimum >= self.start {
                // No event in the block can denote a free local.
                self.cursor |= self.cursor + 1;
            } else {
                self.cursor += 1;
                if event.previous < self.start {
                    self.remaining -= 1;
                    return Some(event.local);
                }
            }
        }
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        (self.remaining, Some(self.remaining))
    }
}

impl ExactSizeIterator for Locals<'_> {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn indexed_intervals_agree_with_a_direct_scan() {
        // Enumerate every backward predecessor array of length seven,
        // including self-links for declarations. Label events by position
        // so even a repeated read at the wrong position is detectable.
        const N: usize = 7;
        for mut encoding in 0..(1..=N).product() {
            let mut table = Builder::new(N);
            let mut intervals = Vec::new();
            for end in 0..=N {
                if end > 0 {
                    table.push(Local(end - 1), encoding % end);
                    encoding /= end;
                }
                for start in 0..=end {
                    intervals.push((start..end, table.plan(start)));
                }
            }
            let uses = table.finish();
            for (range, plan) in intervals {
                let mut actual = uses.captures(plan);
                for event in &uses.events[range.clone()] {
                    if event.previous < range.start {
                        assert_eq!(actual.next(), Some(event.local));
                    }
                }
                assert_eq!(actual.len(), 0);
                assert_eq!(actual.next(), None);
            }
        }
    }
}

//! A lexical traversal gives each piece of code a contiguous interval of
//! declarations and reads. Keep the previous occurrence of the same local
//! at each read. Only its first read in the interval can point outside,
//! and it does so exactly when the local was declared outside.
//!
//! Nested functions can all use the same large set of outer variables.
//! Store a start and a count per plan instead of duplicating that set.

use super::Local;

/// An environment projection. Use [`super::Unit::captures`] to read it.
#[derive(Clone, Copy, Debug)]
pub struct CapturePlan {
    start: usize,
    count: usize,
}

impl CapturePlan {
    // Input analysis replaces this slot before publishing a unit.
    pub(super) const PENDING: Self = Self { start: 0, count: 0 };

    /// How many distinct locals the plan requires.
    pub fn len(self) -> usize {
        self.count
    }

    pub fn is_empty(self) -> bool {
        self.count == 0
    }
}

struct Event {
    local: Local,
    previous: usize,
    minimum: usize,
}

#[derive(Default)]
pub(super) struct Builder {
    events: Vec<Event>,
    last: Vec<Option<usize>>,
    counts: Vec<usize>,
}

impl Builder {
    pub fn position(&self) -> usize {
        self.events.len()
    }

    pub fn declare(&mut self, local: Local) {
        // Local numbering follows emission, which can visit siblings
        // in a different order from the lexical traversal.
        if local.0 >= self.last.len() {
            self.last.resize(local.0 + 1, None);
        }
        debug_assert!(self.last[local.0].is_none());
        self.last[local.0] = Some(self.position());
        self.push(local, self.position());
    }

    pub fn read(&mut self, local: Local) {
        let position = self.position();
        let previous = self.last[local.0]
            .replace(position)
            .expect("declared local");
        self.push(local, previous);
    }

    fn push(&mut self, local: Local, previous: usize) {
        // Grow the Fenwick tree in powers of two. Only the new root
        // covers earlier positions, and each has one predecessor.
        if self.position() == self.counts.len() {
            let size = (2 * self.position()).max(1);
            self.counts.resize(size, 0);
            self.counts[size - 1] = self.position();
        }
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

    pub fn plan(&self, start: usize) -> CapturePlan {
        // Exactly 'start' events before the interval have a predecessor
        // before 'start'. The others counted by this prefix are free reads.
        let mut total = 0;
        let mut i = start;
        while i != 0 {
            total += self.counts[i - 1];
            i &= i - 1;
        }
        CapturePlan {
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
    pub fn captures(&self, plan: CapturePlan) -> impl ExactSizeIterator<Item = Local> + '_ {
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
            let mut table = Builder::default();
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

//! Stable slot numbers. Only an unreachable object can lose its slot.

use std::ops::{Index, IndexMut};

pub(super) struct Table<T> {
    slots: Vec<Option<T>>,
    free: Vec<usize>,
}

impl<T> Table<T> {
    pub fn new() -> Self {
        Self {
            slots: Vec::new(),
            free: Vec::new(),
        }
    }

    pub fn insert(&mut self, object: T) -> usize {
        if let Some(i) = self.free.pop() {
            debug_assert!(self.slots[i].is_none());
            self.slots[i] = Some(object);
            i
        } else {
            let i = self.slots.len();
            self.slots.push(Some(object));
            i
        }
    }

    pub fn occupied(&self) -> usize {
        self.slots.len() - self.free.len()
    }

    pub fn marks(&self) -> Vec<bool> {
        vec![false; self.slots.len()]
    }

    pub fn sweep(&mut self, marks: &[bool]) {
        debug_assert_eq!(self.slots.len(), marks.len());
        // Discard the empty suffix so a past peak doesn't determine the
        // cost of every future sweep. Reuse low holes before growing again.
        self.slots
            .truncate(marks.iter().rposition(|&live| live).map_or(0, |i| i + 1));
        self.free.clear();
        for (i, slot) in self.slots.iter_mut().enumerate().rev() {
            if !marks[i] {
                *slot = None;
                self.free.push(i);
            }
        }
    }
}

impl<T> Index<usize> for Table<T> {
    type Output = T;

    fn index(&self, index: usize) -> &T {
        self.slots[index].as_ref().expect("live heap slot")
    }
}

impl<T> IndexMut<usize> for Table<T> {
    fn index_mut(&mut self, index: usize) -> &mut T {
        self.slots[index].as_mut().expect("live heap slot")
    }
}

#[cfg(test)]
mod tests {
    use super::Table;

    #[test]
    fn sweep_reuses_holes_and_tail_without_moving_survivors() {
        let mut table = Table::new();
        for i in 0..6 {
            assert_eq!(table.insert(i), i);
        }
        table.sweep(&[false, true, false, true, false, false]);
        assert_eq!(table.occupied(), 2);
        assert_eq!(table.insert(11), 0);
        assert_eq!(table.insert(12), 2);
        assert_eq!(table.insert(13), 4);
        assert_eq!((table[1], table[3]), (1, 3));
        table.sweep(&[false; 5]);
        assert_eq!(table.occupied(), 0);
        assert_eq!(table.insert(99), 0);
    }
}

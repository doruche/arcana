//! Non-moving storage. One bit per slot records existing objects, so a
//! survivor at a high index needn't make every sweep revisit every hole.

use std::ops::{Index, IndexMut};

const WIDTH: usize = u64::BITS as usize;

#[derive(Default)]
pub(super) struct Marks(Vec<u64>);

impl Marks {
    fn empty(len: usize) -> Self {
        Self(vec![0; len.div_ceil(WIDTH)])
    }

    pub fn contains(&self, i: usize) -> bool {
        self.0[i / WIDTH] & (1 << (i % WIDTH)) != 0
    }

    pub fn insert(&mut self, i: usize) -> bool {
        let word = &mut self.0[i / WIDTH];
        let mask = 1 << (i % WIDTH);
        let new = *word & mask == 0;
        *word |= mask;
        new
    }
}

pub(super) struct Table<T> {
    slots: Vec<Option<T>>,
    occupied: Marks,
    free: Vec<usize>,
}

impl<T> Table<T> {
    pub fn new() -> Self {
        Self {
            slots: Vec::new(),
            occupied: Marks::default(),
            free: Vec::new(),
        }
    }

    pub fn insert(&mut self, object: T) -> usize {
        let i = if let Some(i) = self.free.pop() {
            debug_assert!(self.slots[i].is_none());
            self.slots[i] = Some(object);
            i
        } else {
            let i = self.slots.len();
            if i.is_multiple_of(WIDTH) {
                self.occupied.0.push(0);
            }
            self.slots.push(Some(object));
            i
        };
        let vacant = self.occupied.insert(i);
        debug_assert!(vacant);
        i
    }

    pub fn occupied(&self) -> usize {
        self.slots.len() - self.free.len()
    }

    pub fn marks(&self) -> Marks {
        Marks::empty(self.slots.len())
    }

    pub fn sweep(&mut self, mut marks: Marks) {
        debug_assert_eq!(self.occupied.0.len(), marks.0.len());
        // Drop a substantial empty suffix in bulk. Avoid filtering the
        // free list on every small change in the highest surviving index.
        let words = marks.0.iter().rposition(|&w| w != 0).map_or(0, |i| i + 1);
        if words <= marks.0.len() / 2 {
            marks.0.truncate(words);
            self.slots.truncate(words * WIDTH);
            self.free.retain(|&i| i < self.slots.len());
        }
        for (block, (&used, &live)) in self.occupied.0.iter().zip(&marks.0).enumerate().rev() {
            debug_assert_eq!(live & !used, 0);
            let mut dead = used & !live;
            while dead != 0 {
                let i = block * WIDTH + dead.trailing_zeros() as usize;
                self.slots[i] = None;
                self.free.push(i);
                dead &= dead - 1;
            }
        }
        self.occupied = marks;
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
    use super::{Table, WIDTH};

    #[test]
    fn sweep_reuses_holes_and_tail_without_moving_survivors() {
        let mut table = Table::new();
        let n = WIDTH * 16 + 1;
        for i in 0..n {
            assert_eq!(table.insert(i), i);
        }
        for keep in [[0, WIDTH, n - 1], [0, WIDTH, WIDTH + 1], [1, 3, 4]] {
            let mut marks = table.marks();
            for i in keep {
                assert!(marks.insert(i));
                assert!(!marks.insert(i));
            }
            table.sweep(marks);
            assert_eq!(table.occupied(), 3);
            // A second collection with the same live set mustn't append
            // duplicate free slots. Then refill in whatever order is free.
            let mut marks = table.marks();
            for i in keep {
                marks.insert(i);
            }
            table.sweep(marks);
            for _ in 3..n {
                let i = table.insert(usize::MAX);
                assert!(i < n && !keep.contains(&i));
                table[i] = i;
            }
            for i in 0..n {
                assert_eq!(table[i], i);
            }
        }
        table.sweep(table.marks());
        assert_eq!(table.occupied(), 0);
        assert_eq!(table.insert(99), 0);
    }
}

use crate::population::ShapeId;

const FIRST_BUCKETS: usize = 64;

pub type Handle = usize;

/// The engine calls its shapes by handles and gives the last one that came back out first.
#[derive(Clone, Debug, Default)]
pub struct Pool {
    places: Vec<Handle>,
    shapes: Vec<Option<ShapeId>>,
    returned: Vec<Handle>,
}

impl Pool {
    pub fn add(&mut self, shape: ShapeId) -> Handle {
        let handle = self.returned.pop().unwrap_or(self.places.len());
        self.places.push(handle);
        if handle == self.shapes.len() {
            self.shapes.push(None);
        }
        self.shapes[handle] = Some(shape);
        handle
    }

    pub fn remove(&mut self, shape: ShapeId) -> Option<Handle> {
        let place = self.places.iter().position(|handle| self.shapes[*handle] == Some(shape))?;
        let handle = self.places.swap_remove(place);
        self.shapes[handle] = None;
        self.returned.push(handle);
        Some(handle)
    }

    pub fn is_empty(&self) -> bool {
        self.places.is_empty()
    }

    pub fn shape(&self, handle: Handle) -> Option<ShapeId> {
        self.shapes[handle]
    }

    pub fn shapes(&self) -> impl Iterator<Item = ShapeId> {
        self.places.iter().filter_map(|handle| self.shapes[*handle])
    }
}

#[derive(Clone, Copy, Debug)]
struct Entry {
    handle: Handle,
    next: Option<usize>,
}

/// The engine walks through its hash table when shapes leave the list of new ones, so the order in the table counts.
#[derive(Clone, Debug)]
pub struct Handles {
    buckets: Vec<Option<usize>>,
    entries: Vec<Entry>,
    returned: Vec<usize>,
}

impl Default for Handles {
    fn default() -> Self {
        Self { buckets: vec![None; FIRST_BUCKETS], entries: vec![], returned: vec![] }
    }
}

impl Handles {
    fn bucket_of(&self, handle: Handle) -> usize {
        let mut key = handle as u32;
        key = key.wrapping_add(!(key << 15));
        key ^= key >> 10;
        key = key.wrapping_add(key << 3);
        key ^= key >> 6;
        key = key.wrapping_add(!(key << 11));
        key ^= key >> 16;
        key as usize & (self.buckets.len() - 1)
    }

    pub fn insert(&mut self, handle: Handle) {
        if self.returned.is_empty() && self.entries.len() == self.buckets.len() / 4 * 3 {
            self.grow();
        }
        let bucket = self.bucket_of(handle);
        let entry = Entry { handle, next: self.buckets[bucket] };
        let place = if let Some(place) = self.returned.pop() {
            self.entries[place] = entry;
            place
        } else {
            self.entries.push(entry);
            self.entries.len() - 1
        };
        self.buckets[bucket] = Some(place);
    }

    fn grow(&mut self) {
        self.buckets = vec![None; self.buckets.len() * 2];
        for place in 0..self.entries.len() {
            let bucket = self.bucket_of(self.entries[place].handle);
            self.entries[place].next = self.buckets[bucket].replace(place);
        }
    }

    pub fn remove(&mut self, handle: Handle) {
        let bucket = self.bucket_of(handle);
        let (mut before, mut now): (Option<usize>, _) = (None, self.buckets[bucket]);
        while let Some(place) = now {
            let entry = self.entries[place];
            if entry.handle == handle {
                match before {
                    Some(before) => self.entries[before].next = entry.next,
                    None => self.buckets[bucket] = entry.next,
                }
                self.returned.push(place);
                return;
            }
            (before, now) = (now, entry.next);
        }
    }

    pub fn clear(&mut self) {
        self.buckets.fill(None);
        self.entries.clear();
        self.returned.clear();
    }

    pub fn is_empty(&self) -> bool {
        self.entries.len() == self.returned.len()
    }

    pub fn iter(&self) -> impl Iterator<Item = Handle> {
        let next = |place: &usize| self.entries[*place].next;
        let places = self.buckets.iter().flat_map(move |first| std::iter::successors(*first, next));
        places.map(|place| self.entries[place].handle)
    }
}

#[cfg(test)]
mod tests {
    use super::{Handles, Pool};

    #[test]
    fn the_last_handle_that_came_back_goes_out_first() {
        let mut pool = Pool::default();
        assert_eq!([7, 8, 9].map(|shape| pool.add(shape)), [0, 1, 2]);
        assert_eq!([7, 8].map(|shape| pool.remove(shape)), [Some(0), Some(1)]);
        assert_eq!(pool.shapes().collect::<Vec<_>>(), [9]);
        assert_eq!([5, 6, 4].map(|shape| pool.add(shape)), [1, 0, 3]);
        assert_eq!(pool.shape(3), Some(4));
    }

    #[test]
    fn the_table_is_walked_in_the_order_of_the_engine() {
        const TOLD_BY_THE_ENGINE_FOR_THE_FIRST_50: [usize; 50] = [
            42, 44, 37, 18, 9, 22, 19, 6, 1, 10, 30, 8, 29, 41, 25, 4, 40, 48, 36, 33, 32, 31, 35, 13, 0, 17, 16, 7,
            21, 3, 34, 24, 39, 14, 46, 45, 11, 26, 5, 49, 2, 38, 15, 27, 20, 47, 28, 23, 43, 12,
        ];
        const TOLD_BY_THE_ENGINE_FROM_401: [usize; 12] = [403, 410, 405, 411, 409, 406, 412, 402, 408, 401, 407, 404];
        let walked = |handles: std::ops::Range<usize>| {
            let mut table = Handles::default();
            handles.for_each(|handle| table.insert(handle));
            table.iter().collect::<Vec<_>>()
        };
        assert_eq!(walked(0..50), TOLD_BY_THE_ENGINE_FOR_THE_FIRST_50);
        assert_eq!(walked(401..413), TOLD_BY_THE_ENGINE_FROM_401);
    }

    #[test]
    fn a_handle_that_left_is_not_met_any_more() {
        let mut table = Handles::default();
        (401..413).for_each(|handle| table.insert(handle));
        for handle in [405, 403, 404] {
            table.remove(handle);
        }
        assert_eq!(table.iter().collect::<Vec<_>>(), [410, 411, 409, 406, 412, 402, 408, 401, 407]);
        table.clear();
        assert!(table.iter().next().is_none());
    }
}

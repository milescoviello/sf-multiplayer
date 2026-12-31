use std::collections::HashMap;
use std::hash::Hash;

/// The runtime of the game goes through a dictionary from which nothing was removed in the order in which it was filled.
#[derive(Clone, Debug)]
pub struct Dictionary<K, V> {
    places: HashMap<K, usize>,
    entries: Vec<(K, V)>,
}

impl<K, V> Default for Dictionary<K, V> {
    fn default() -> Self {
        Self { places: HashMap::new(), entries: vec![] }
    }
}

impl<K: Clone + Eq + Hash, V> Dictionary<K, V> {
    pub fn contains_key(&self, key: &K) -> bool {
        self.places.contains_key(key)
    }

    pub fn get(&self, key: &K) -> Option<&V> {
        self.places.get(key).map(|place| &self.entries[*place].1)
    }

    pub fn get_mut(&mut self, key: &K) -> Option<&mut V> {
        self.places.get(key).map(|place| &mut self.entries[*place].1)
    }

    pub fn set(&mut self, key: K, value: V) {
        let next = self.entries.len();
        let place = *self.places.entry(key.clone()).or_insert(next);
        if place == next {
            self.entries.push((key, value));
        } else {
            self.entries[place].1 = value;
        }
    }

    pub fn get_or_add(&mut self, key: K, make: impl FnOnce() -> V) -> &mut V {
        let next = self.entries.len();
        let place = *self.places.entry(key.clone()).or_insert(next);
        if place == next {
            self.entries.push((key, make()));
        }
        &mut self.entries[place].1
    }

    pub fn iter(&self) -> impl Iterator<Item = &(K, V)> {
        self.entries.iter()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn clear(&mut self) {
        self.places.clear();
        self.entries.clear();
    }
}

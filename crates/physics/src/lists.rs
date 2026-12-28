use std::collections::BTreeMap;

use crate::population::ShapeId;
use crate::scene::{BodyId, Key, Scene};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Owner {
    Body(BodyId),
    Ground(ShapeId),
}

#[derive(Clone, Debug, Default)]
struct List {
    keys: Vec<Key>,
    awake: usize,
}

/// The engine keeps a list of pairs for every body, those that are awake in front. Where one leaves, the last one of its
/// part takes the place, so the order in which a body gives its pairs up depends on what left before.
#[derive(Clone, Debug, Default)]
pub(crate) struct Lists {
    of: BTreeMap<Owner, List>,
}

fn sorted((one, other): Key) -> Key {
    (one.min(other), one.max(other))
}

impl List {
    fn add(&mut self, key: Key, is_awake: bool) {
        self.keys.push(key);
        self.set_awake(self.keys.len() - 1, is_awake);
    }

    fn remove(&mut self, at: usize) {
        let at = self.set_awake(at, false);
        self.keys.swap_remove(at);
    }

    fn set_awake(&mut self, at: usize, is_awake: bool) -> usize {
        if (at < self.awake) == is_awake {
            return at;
        }
        self.awake = if is_awake { self.awake + 1 } else { self.awake - 1 };
        let border = if is_awake { self.awake - 1 } else { self.awake };
        self.keys.swap(at, border);
        border
    }
}

impl Lists {
    pub(crate) fn of(&self, owner: Owner) -> Vec<Key> {
        self.of.get(&owner).map(|list| list.keys.clone()).unwrap_or_default()
    }

    pub(crate) fn add(&mut self, owners: [Owner; 2], key: Key, is_awake: bool) {
        for owner in owners {
            self.of.entry(owner).or_default().add(sorted(key), is_awake);
        }
    }

    pub(crate) fn remove(&mut self, owners: [Owner; 2], key: Key) {
        self.at(owners, key, List::remove);
    }

    pub(crate) fn set_awake(&mut self, owners: [Owner; 2], key: Key, is_awake: bool) {
        self.at(owners, key, |list, at| _ = list.set_awake(at, is_awake));
    }

    fn at(&mut self, owners: [Owner; 2], key: Key, change: impl Fn(&mut List, usize)) {
        for owner in owners {
            if let Some(list) = self.of.get_mut(&owner)
                && let Some(at) = list.keys.iter().position(|own| *own == sorted(key))
            {
                change(list, at);
                if list.keys.is_empty() {
                    self.of.remove(&owner);
                }
            }
        }
    }
}

impl Scene {
    fn owner(&self, shape: ShapeId) -> Owner {
        self.shapes[shape].body.map_or(Owner::Ground(shape), Owner::Body)
    }

    fn owners(&self, key: Key) -> [Owner; 2] {
        [self.owner(key.0), self.owner(key.1)]
    }

    pub(crate) fn listed_with(&self, shape: ShapeId) -> Vec<Key> {
        let listed = self.lists.of(self.owner(shape)).into_iter();
        listed.filter(|key| key.0 == shape || key.1 == shape).collect()
    }

    /// A new pair with the ground is listed as if it were asleep, and wakes only when all new pairs are listed.
    pub(crate) fn list(&mut self, new: &[Key]) {
        let mut late = Vec::new();
        for key in new {
            let (owners, is_awake) = (self.owners(*key), self.is_awake(key));
            let is_on_the_ground = owners.iter().any(|owner| matches!(owner, Owner::Ground(_)));
            self.lists.remove(owners, *key);
            self.lists.add(owners, *key, is_awake && !is_on_the_ground);
            late.extend((is_awake && is_on_the_ground).then_some((owners, *key)));
        }
        for (owners, key) in late {
            self.lists.set_awake(owners, key, true);
        }
    }

    pub(crate) fn unlist(&mut self, key: Key) {
        self.lists.remove(self.owners(key), key);
    }

    pub(crate) fn list_who_woke_or_fell_asleep(&mut self, before: &[bool]) {
        let changed = |body: &BodyId| self.bodies[*body].sleep.asleep != before[*body];
        for body in (0..self.bodies.len()).filter(changed).collect::<Vec<_>>() {
            for key in self.lists.of(Owner::Body(body)) {
                self.lists.set_awake(self.owners(key), key, self.is_awake(&key));
            }
        }
    }

    pub(crate) fn is_awake(&self, key: &Key) -> bool {
        [key.0, key.1].iter().filter_map(|shape| self.movable(*shape)).any(|body| !self.bodies[body].sleep.asleep)
    }
}

#[cfg(test)]
mod tests {
    use super::{Lists, Owner};

    const OWN: Owner = Owner::Body(0);

    fn list_of(awake: &[usize], asleep: &[usize]) -> Lists {
        let mut lists = Lists::default();
        for (others, is_awake) in [(asleep, false), (awake, true)] {
            for other in others {
                lists.add([OWN, Owner::Ground(*other)], (*other, 0), is_awake);
            }
        }
        lists
    }

    fn others(lists: &Lists) -> Vec<usize> {
        lists.of(OWN).into_iter().map(|(_, other)| other).collect()
    }

    #[test]
    fn the_last_pair_takes_the_place_of_one_that_leaves() {
        let mut lists = list_of(&[1, 2, 3, 4, 5], &[]);
        lists.remove([OWN, Owner::Ground(2)], (0, 2));
        assert_eq!(others(&lists), [1, 5, 3, 4]);
    }

    #[test]
    fn pairs_that_are_awake_stay_in_front() {
        let mut lists = list_of(&[1, 2], &[3, 4, 5]);
        assert_eq!(others(&lists), [1, 2, 5, 3, 4]);
        lists.set_awake([OWN, Owner::Ground(1)], (0, 1), false);
        assert_eq!(others(&lists), [2, 1, 5, 3, 4]);
        lists.remove([OWN, Owner::Ground(2)], (0, 2));
        assert_eq!(others(&lists), [4, 1, 5, 3]);
    }
}

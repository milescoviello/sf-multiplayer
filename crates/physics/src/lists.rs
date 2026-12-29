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
    of_moving_bodies: usize,
}

/// The engine keeps a list of pairs for every body, those of two moving bodies in front. Where one leaves, the last one of
/// its part takes the place, so the order in which a body gives its pairs up depends on what left before.
#[derive(Clone, Debug, Default)]
pub(crate) struct Lists {
    of: BTreeMap<Owner, List>,
}

fn sorted((one, other): Key) -> Key {
    (one.min(other), one.max(other))
}

impl List {
    fn add(&mut self, key: Key, is_of_moving_bodies: bool) {
        self.keys.push(key);
        if is_of_moving_bodies {
            let last = self.keys.len() - 1;
            self.keys.swap(self.of_moving_bodies, last);
            self.of_moving_bodies += 1;
        }
    }

    fn remove(&mut self, mut at: usize) {
        if at < self.of_moving_bodies {
            self.of_moving_bodies -= 1;
            self.keys.swap(at, self.of_moving_bodies);
            at = self.of_moving_bodies;
        }
        self.keys.swap_remove(at);
    }
}

impl Lists {
    pub(crate) fn of(&self, owner: Owner) -> Vec<Key> {
        self.of.get(&owner).map(|list| list.keys.clone()).unwrap_or_default()
    }

    pub(crate) fn add(&mut self, owners: [Owner; 2], key: Key, is_of_moving_bodies: bool) {
        for owner in owners {
            self.of.entry(owner).or_default().add(sorted(key), is_of_moving_bodies);
        }
    }

    pub(crate) fn remove(&mut self, owners: [Owner; 2], key: Key) {
        for owner in owners {
            if let Some(list) = self.of.get_mut(&owner)
                && let Some(at) = list.keys.iter().position(|own| *own == sorted(key))
            {
                list.remove(at);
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

    pub(crate) fn list(&mut self, new: &[Key]) {
        for key in new {
            let owners = self.owners(*key);
            let is_of_moving_bodies = [key.0, key.1].iter().all(|shape| self.movable(*shape).is_some());
            self.lists.remove(owners, *key);
            self.lists.add(owners, *key, is_of_moving_bodies);
        }
    }

    pub(crate) fn unlist(&mut self, key: Key) {
        self.lists.remove(self.owners(key), key);
    }

    pub(crate) fn is_awake(&self, key: &Key) -> bool {
        [key.0, key.1].iter().filter_map(|shape| self.movable(*shape)).any(|body| !self.bodies[body].sleep.asleep)
    }
}

#[cfg(test)]
mod tests {
    use super::{Lists, Owner};

    const OWN: Owner = Owner::Body(0);

    fn list_of(moving: &[usize], ground: &[usize]) -> Lists {
        let mut lists = Lists::default();
        for (others, is_of_moving_bodies) in [(ground, false), (moving, true)] {
            for other in others {
                lists.add([OWN, Owner::Ground(*other)], (*other, 0), is_of_moving_bodies);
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
    fn pairs_of_two_moving_bodies_stay_in_front() {
        let mut lists = list_of(&[1, 2], &[3, 4, 5]);
        assert_eq!(others(&lists), [1, 2, 5, 3, 4]);
        lists.remove([OWN, Owner::Ground(1)], (0, 1));
        assert_eq!(others(&lists), [2, 4, 5, 3]);
    }
}

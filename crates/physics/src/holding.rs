use crate::math::{Transform, Vec3};
use crate::scene::{BodyId, Key, Pair, Scene};

#[derive(Clone)]
pub(crate) struct Early {
    pub(crate) key: Key,
    pub(crate) id: Option<usize>,
    pub(crate) uncounted_by: Option<BodyId>,
    pub(crate) has_met_before: bool,
}

impl Early {
    pub(crate) fn new(key: Key) -> Self {
        Self { key, id: None, uncounted_by: None, has_met_before: false }
    }
}

impl Scene {
    pub fn set_kinematic(&mut self, body: BodyId, on: bool) {
        if self.bodies[body].is_kinematic == on {
            return;
        }
        let mut is_met = false;
        for key in self.listed_pairs(body) {
            let early = match self.pairs.remove(&key) {
                Some(pair) => self.filtered_anew(body, key, &pair),
                None => Early::new(key),
            };
            is_met |= early.id.is_some() && self.is_awake(&key);
            self.met_early.push(early);
        }
        if is_met && !on {
            self.misplaced.push(body);
        }
        let is_here = |key: &Key| [key.0, key.1].iter().any(|shape| self.shapes[*shape].body == Some(body));
        self.held_pairs.retain(|(_, key)| !is_here(key));
        self.groups.hold(body, on);
        let changed = &mut self.bodies[body];
        changed.is_kinematic = on;
        (changed.velocity, changed.spin) = (Vec3::ZERO, Vec3::ZERO);
        changed.sleep.asleep = false;
        changed.sleep.disturb();
    }

    /// The engine keeps the pairs of bodies that are awake at the front of a body's list: a new one changes places with
    /// the first of the others.
    fn listed_pairs(&self, body: BodyId) -> Vec<Key> {
        let is_here = |key: &Key| [key.0, key.1].iter().any(|shape| self.shapes[*shape].body == Some(body));
        let known =
            self.pairs.iter().filter(|(key, _)| is_here(key)).map(|(key, pair)| (pair.born, *key, self.is_awake(key)));
        let held = self.held_pairs.iter().filter(|(_, key)| is_here(key)).map(|(born, key)| (*born, *key, false));
        let mut by_age: Vec<(u64, Key, bool)> = known.chain(held).collect();
        by_age.sort_unstable();
        let mut listed = Vec::with_capacity(by_age.len());
        let mut in_front = 0;
        for (_, key, is_awake) in by_age {
            listed.push(key);
            if is_awake {
                let last = listed.len() - 1;
                listed.swap(in_front, last);
                in_front += 1;
            }
        }
        listed
    }

    fn is_awake(&self, key: &Key) -> bool {
        [key.0, key.1].iter().filter_map(|shape| self.movable(*shape)).any(|body| !self.bodies[body].sleep.asleep)
    }

    fn filtered_anew(&mut self, body: BodyId, key: Key, pair: &Pair) -> Early {
        let moves = |shape: usize| self.movable(shape).is_some_and(|other| other != body);
        let has_met_before = !pair.contacts.is_empty() && (moves(key.0) || moves(key.1));
        if !has_met_before {
            self.let_go(key, pair);
        }
        let uncounted_by = [key.0, key.1].into_iter().find_map(|shape| self.movable(shape));
        let key = (key.0.min(key.1), key.0.max(key.1));
        Early { key, id: pair.id, uncounted_by, has_met_before }
    }

    /// For one step after a body was let go while one that is awake was near, the engine takes its center of mass for
    /// its own place when it looks for contacts, though not when it looks for what is near.
    pub(crate) fn places_of_contact(&mut self, mut poses: Vec<Transform>) -> Vec<Transform> {
        for body in std::mem::take(&mut self.misplaced) {
            for (shape, pose) in self.shapes.iter().zip(&mut poses).filter(|(shape, _)| shape.body == Some(body)) {
                *pose = self.bodies[body].center_to_world.child(&shape.place);
            }
        }
        poses
    }
}

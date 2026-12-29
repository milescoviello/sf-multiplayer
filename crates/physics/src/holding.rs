use crate::groups::Hold;
use crate::lists::Owner;
use crate::math::Vec3;
use crate::scene::{BodyId, Key, Pair, Scene};
use crate::sleep::Sleep;

#[derive(Clone)]
pub(crate) struct Early {
    pub(crate) key: Key,
    pub(crate) id: Option<usize>,
    pub(crate) has_met_before: bool,
}

impl Early {
    pub(crate) fn new(key: Key) -> Self {
        Self { key, id: None, has_met_before: false }
    }
}

impl Scene {
    pub fn set_kinematic(&mut self, body: BodyId, on: bool) {
        if self.bodies[body].is_kinematic == on {
            return;
        }
        let mut is_met = false;
        let is_early = |key: &Key| self.met_early.iter().any(|early| early.key == *key);
        let listed = self.lists.of(Owner::Body(body)).into_iter().filter(|key| !is_early(key)).collect::<Vec<_>>();
        for listed in listed {
            let key = self.moving_first(listed);
            let early = match self.pairs.remove(&key) {
                Some(pair) => self.filtered_anew(body, key, &pair),
                None => Early::new(listed),
            };
            is_met |= early.id.is_some() && self.is_awake(&key);
            self.met_early.push(early);
        }
        if is_met && !on {
            self.filtered_bodies.push(body);
        }
        self.groups.hold(body, on);
        let changed = &mut self.bodies[body];
        changed.is_kinematic = on;
        (changed.velocity, changed.spin) = (Vec3::ZERO, Vec3::ZERO);
        (changed.push, changed.spin_push) = (Vec3::ZERO, Vec3::ZERO);
        (changed.kick, changed.spin_kick) = (Vec3::ZERO, Vec3::ZERO);
        changed.sleep = if on { Sleep::RESTING } else { Sleep::default() };
        self.part_the_held();
    }

    fn part_the_held(&mut self) {
        let is_held = |shape: usize| self.movable(shape).is_none();
        let parted: Vec<usize> = (0..self.met_early.len())
            .filter(|at| {
                let Early { key, has_met_before, .. } = self.met_early[*at];
                has_met_before && is_held(key.0) && is_held(key.1)
            })
            .collect();
        for at in parted {
            self.met_early[at].has_met_before = false;
            let key = self.moving_first(self.met_early[at].key);
            self.lost.push(Hold::Touch(key));
        }
    }

    fn filtered_anew(&mut self, body: BodyId, key: Key, pair: &Pair) -> Early {
        let moves = |shape: usize| self.movable(shape).is_some_and(|other| other != body);
        let has_met_before = !pair.contacts.is_empty() && (moves(key.0) || moves(key.1));
        if !has_met_before {
            self.let_go(key, pair);
        }
        let key = (key.0.min(key.1), key.0.max(key.1));
        Early { key, id: pair.id, has_met_before }
    }
}

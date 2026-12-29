use crate::groups::Hold;
use crate::lists::Owner;
use crate::math::{Quat, Transform, Vec3};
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

fn speed_between(from: &Transform, to: &Transform, steps_in_a_second: f32) -> [Vec3; 2] {
    const LEAST_TURN: f32 = 1e-8;
    let velocity = (to.position - from.position) * steps_in_a_second;
    let turn = to.rotation * from.rotation.conjugate();
    let Quat { x, y, z, w } = if turn.w < 0.0 { turn * -1.0 } else { turn };
    let squares = y * y + x * x + z * z;
    if squares < LEAST_TURN * LEAST_TURN {
        return [velocity, Vec3::ZERO];
    }
    let share = 1.0 / squares.sqrt();
    let half = f64::from(squares * share).atan2(f64::from(w)) as f32;
    let angle = if w.abs() < LEAST_TURN { std::f32::consts::PI } else { half * 2.0 };
    [velocity, Vec3 { x, y, z } * share * angle * steps_in_a_second]
}

impl Scene {
    /// Unity puts a held body that a script moves at its new place and makes that place its target as well. The two
    /// rotations are rounded differently, and the next step turns the body from one to the other.
    pub fn lead(&mut self, body: BodyId, position: Vec3) {
        let own = &self.bodies[body];
        let from = self.targets.get(&body).unwrap_or(&own.center_to_world);
        let rotation = from.child(&own.center_in_body.inverse()).rotation.normalized();
        self.targets.insert(body, Transform { rotation, position }.child(&own.center_in_body));
    }

    pub(crate) fn speed_up_the_led(&mut self) {
        let steps_in_a_second = 1.0 / self.settings.step_seconds;
        for (body, target) in &self.targets {
            let own = &mut self.bodies[*body];
            [own.velocity, own.spin] = speed_between(&own.center_to_world, target, steps_in_a_second);
        }
    }

    /// A led body stays awake for two more steps after it has reached its last target.
    pub(crate) fn reach_the_targets(&mut self) {
        const SETTLES_FOR_STEPS: u8 = 2;
        self.settling.retain(|_, steps_left| {
            *steps_left -= 1;
            *steps_left > 0
        });
        for (body, target) in std::mem::take(&mut self.targets) {
            self.bodies[body].center_to_world = target;
            self.body_was_placed(body);
            self.settling.insert(body, SETTLES_FOR_STEPS);
        }
    }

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
        self.targets.remove(&body);
        self.settling.remove(&body);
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

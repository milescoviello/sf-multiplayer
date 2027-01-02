use crate::groups::Hold;
use crate::lists::{Owner, sorted};
use crate::math::{Quat, Transform, Vec3};
use crate::scene::{BodyId, Key, Pair, Scene};
use crate::sleep::Sleep;
use crate::unity::pose_rotation;

/// A held body that reached its last target or was woken stays awake for two more steps.
const SETTLES_FOR_STEPS: u8 = 2;

#[derive(Clone)]
pub(crate) struct Early {
    pub(crate) key: Key,
    pub(crate) id: Option<usize>,
    pub(crate) has_met_before: bool,
    pub(crate) was_a_pair: bool,
}

impl Early {
    pub(crate) fn new(key: Key) -> Self {
        Self { key, id: None, has_met_before: false, was_a_pair: false }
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
        self.lead_to(body, &Transform { rotation, position });
    }

    pub fn lead_the_turn(&mut self, body: BodyId, rotation: Quat) {
        let own = &self.bodies[body];
        let from = self.targets.get(&body).unwrap_or(&own.center_to_world);
        let position = from.child(&own.center_in_body.inverse()).position;
        self.lead_to(body, &Transform { rotation: rotation.normalized(), position });
    }

    pub fn lead_to(&mut self, body: BodyId, place: &Transform) {
        self.targets.insert(body, place.child(&self.bodies[body].center_in_body));
        self.led_by_their_objects.insert(body);
    }

    /// After a step the engine puts the objects of all bodies that are awake where the bodies are. A held body hears of it
    /// as if a script had moved its object, and takes the place back as the object stores it. Of an object that is there
    /// already it hears only while objects are smoothed.
    pub(crate) fn show_who_was_woken(&mut self) {
        let is_led = |body: &BodyId| self.led_by_their_objects.contains(body);
        let woken: Vec<BodyId> = self.settling.keys().filter(|body| !is_led(body)).copied().collect();
        for body in woken {
            let own = self.local_of(body, &self.bodies[body].pose());
            if own == self.local_of_the_object(body) && !self.smoothing.has(body) {
                continue;
            }
            self.stored_places.insert(body, own);
            let Transform { position, rotation } = self.place_of_the_object(body);
            self.place(body, &Transform { position, rotation: pose_rotation(rotation) });
            self.lead_to(body, &Transform { position, rotation: rotation.normalized() });
            self.stored_places.insert(body, own);
        }
    }

    pub(crate) fn speed_up_the_led(&mut self) {
        let steps_in_a_second = 1.0 / self.settings.step_seconds;
        for (body, own) in self.bodies.iter_mut().enumerate().filter(|(_, own)| own.is_kinematic) {
            [own.velocity, own.spin] = self
                .targets
                .get(&body)
                .map_or([Vec3::ZERO; 2], |target| speed_between(&own.center_to_world, target, steps_in_a_second));
        }
    }

    pub(crate) fn reach_the_targets(&mut self) {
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
        for listed in self.lists.of(Owner::Body(body)) {
            self.filter_again(listed);
            let known = self.met_early.iter().position(|early| early.key == listed);
            let at = known.unwrap_or_else(|| {
                let key = self.moving_first(listed);
                let early = match self.pairs.remove(&key) {
                    Some(pair) => self.filtered_anew(body, key, &pair),
                    None => Early::new(listed),
                };
                self.met_early.push(early);
                self.met_early.len() - 1
            });
            if on {
                self.let_go_if_held(at, body);
            } else if self.met_early[at].id.is_some() && self.is_awake(&self.moving_first(listed)) {
                let shapes = [listed.0, listed.1].into_iter().filter(|shape| self.shapes[*shape].body == Some(body));
                self.filtered_anew.extend(shapes.map(|shape| (shape, listed)));
            }
        }
        self.groups.hold(body, on);
        self.targets.remove(&body);
        self.settling.remove(&body);
        self.led_by_their_objects.remove(&body);
        let changed = &mut self.bodies[body];
        changed.is_kinematic = on;
        if on {
            (changed.velocity, changed.spin) = (Vec3::ZERO, Vec3::ZERO);
        }
        (changed.push, changed.spin_push) = (Vec3::ZERO, Vec3::ZERO);
        (changed.kick, changed.spin_kick) = (Vec3::ZERO, Vec3::ZERO);
        changed.sleep = if on { Sleep::RESTING } else { Sleep::default() };
    }

    /// A held body falls asleep at once, and then the engine gives up what it shares with others that sleep or never move.
    fn let_go_if_held(&mut self, at: usize, body: BodyId) {
        let moves = |shape: usize| {
            let other = self.shapes[shape].body.filter(|other| *other != body);
            other.is_some_and(|other| !self.bodies[other].is_kinematic || !self.sleeps(other))
        };
        let key = self.met_early[at].key;
        if moves(key.0) || moves(key.1) {
            return;
        }
        let early = &mut self.met_early[at];
        if let Some(id) = early.id.take() {
            self.pair_ids.give_back(id);
        }
        if std::mem::take(&mut early.has_met_before) {
            self.lost.push(Hold::Touch(self.moving_first(key)));
        }
    }

    pub(crate) fn sleeps(&self, body: BodyId) -> bool {
        self.bodies[body].sleep.asleep && !self.settling.contains_key(&body)
    }

    /// The engine counts a held body as asleep again after the first step in which nothing moved or woke it.
    pub(crate) fn was_left_alone(&self, body: BodyId) -> bool {
        self.bodies[body].is_kinematic && self.settling.get(&body) != Some(&SETTLES_FOR_STEPS)
    }

    /// The engine also wakes a held body when a script sets its speed.
    pub fn set_velocity(&mut self, body: BodyId, velocity: Vec3) {
        self.bodies[body].velocity = velocity;
        if self.bodies[body].is_kinematic {
            self.wake_the_held(body);
        } else {
            self.bodies[body].sleep.disturb();
        }
    }

    pub fn slow_down(&mut self, body: BodyId, kept: f32) {
        self.set_velocity(body, self.bodies[body].velocity * kept);
    }

    pub(crate) fn wake_the_held(&mut self, body: BodyId) {
        self.settling.insert(body, SETTLES_FOR_STEPS);
        self.count_its_old_pairs_again(body);
    }

    /// Until the next step the engine counts the old pairs of a held body that wakes or whose own object changes its size.
    pub fn count_its_old_pairs_again(&mut self, body: BodyId) {
        for key in self.lists.of(Owner::Body(body)) {
            let early = self.met_early.iter_mut().find(|early| early.key == key);
            if let Some(early) = early.filter(|early| early.was_a_pair && early.id.is_none()) {
                early.id = Some(self.pair_ids.take());
            }
        }
    }

    pub fn wake_with_its_object(&mut self, body: BodyId) {
        self.wake_the_held(body);
        self.led_by_their_objects.insert(body);
    }

    fn filtered_anew(&mut self, body: BodyId, key: Key, pair: &Pair) -> Early {
        let moves = |shape: usize| self.movable(shape).is_some_and(|other| other != body);
        let has_met_before = !pair.contacts.is_empty() && (moves(key.0) || moves(key.1));
        if !has_met_before {
            self.let_go(key, pair);
        }
        Early { key: sorted(key), id: pair.id, has_met_before, was_a_pair: true }
    }
}

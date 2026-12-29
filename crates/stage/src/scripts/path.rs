use sf_maps::{Node, PathMover};
use sf_physics::Push;
use sf_physics::math::Vec3;
use sf_physics::script::{direction, distance, length};

use super::Script;
use crate::level::{Moment, State};
use crate::vector;

const FARTHEST_PULL: f32 = 5.0;
const ARRIVED: f32 = 1.0;

#[derive(Clone)]
pub struct Path {
    mover: PathMover,
    stops: Vec<Vec3>,
    are_local: bool,
    target: usize,
    since_turn: f32,
    in_range: f32,
}

impl Path {
    pub fn new(mover: &PathMover, nodes: &[Node]) -> Self {
        let are_local = mover.targets.is_empty();
        let stops = if are_local {
            mover.positions.iter().copied().map(vector).collect()
        } else {
            mover.targets.iter().map(|target| vector(nodes[*target as usize].position)).collect()
        };
        Self { mover: mover.clone(), stops, are_local, target: 0, since_turn: 0.0, in_range: 0.0 }
    }
}

impl Script for Path {
    fn state(&self) -> Option<State> {
        Some(State::Path { target: self.target })
    }

    fn follow_the_host(&mut self, state: State) {
        if let State::Path { target } = state
            && target != self.target
        {
            (self.target, self.in_range, self.since_turn) = (target, 0.0, 0.0);
        }
    }

    fn update(&mut self, moment: &mut Moment) {
        let (Some(body), seconds) = (moment.body(), moment.seconds) else { return };
        if std::mem::take(&mut self.are_local) {
            let own = moment.object();
            self.stops.iter_mut().for_each(|stop| *stop = own.point(*stop));
        }
        if !self.mover.auto && !self.mover.can_play && self.target == 0 {
            return;
        }
        self.mover.start_delay -= seconds;
        if self.mover.start_delay > 0.0 {
            return;
        }
        self.since_turn += seconds;
        let speed_up = f64::from(self.mover.speed_up_seconds);
        let since = (self.since_turn - self.mover.change_delay).clamp(0.0, self.mover.speed_up_seconds);
        let speed = (f64::from(since) / speed_up) as f32;
        let from = moment.position(moment.node);
        let mut pull = self.stops[self.target] - from;
        if length(pull) > FARTHEST_PULL {
            pull = direction(pull) * FARTHEST_PULL;
        }
        let share = self.mover.force_multipliers.get(self.target).copied().unwrap_or(1.0);
        let force = pull * share * speed * seconds * self.mover.force;
        moment.stage.scene.bodies[body].shove(force, Push::Acceleration);
        if !moment.is_guest && distance(from, self.stops[self.target]) < ARRIVED {
            self.in_range += seconds;
            if self.in_range > self.mover.change_delay {
                (self.in_range, self.since_turn) = (0.0, 0.0);
                self.target += 1;
                if self.target >= self.stops.len() {
                    self.target = 0;
                    self.mover.can_play = false;
                }
            }
        }
    }
}

use sf_maps::PathMover;
use sf_physics::Push;
use sf_physics::math::Vec3;
use sf_physics::script::{clamp, direction, distance, length};

use super::Script;
use crate::level::State;
use crate::moment::Moment;
use crate::vector;

#[derive(Clone)]
pub struct MoveAlongPathUsingForce {
    own: PathMover,
    positions: Vec<Vec3>,
    are_local: bool,
    counter: f32,
    in_range_counter: f32,
    current_target_id: usize,
}

impl MoveAlongPathUsingForce {
    pub fn start(own: &PathMover, moment: &Moment) -> Self {
        let are_local = own.targets.is_empty();
        let positions = if are_local {
            own.positions.iter().copied().map(vector).collect()
        } else {
            own.targets.iter().map(|target| vector(moment.tree.nodes[*target as usize].position)).collect()
        };
        let (counter, in_range_counter) = (0.0, 0.0);
        Self { own: own.clone(), positions, are_local, counter, in_range_counter, current_target_id: 0 }
    }
}

impl Script for MoveAlongPathUsingForce {
    fn update(&mut self, moment: &mut Moment) {
        let (Some(rig), seconds) = (moment.body(), moment.seconds) else { return };
        if std::mem::take(&mut self.are_local) {
            let transform = moment.object();
            self.positions.iter_mut().for_each(|position| *position = transform.point(*position));
        }
        if !self.own.auto && !self.own.can_play && self.current_target_id == 0 {
            return;
        }
        self.own.start_delay -= seconds;
        if self.own.start_delay > 0.0 {
            return;
        }
        self.counter += seconds;
        let speed_up_time = self.own.speed_up_seconds;
        let since = clamp(self.counter - self.own.change_delay, 0.0, speed_up_time);
        let speed_change_multiplier = (f64::from(since) / f64::from(speed_up_time)) as f32;
        let Some(target) = self.positions.get(self.current_target_id).copied() else { return };
        let here = moment.position(moment.node);
        let mut way = target - here;
        if length(way) > 5.0 {
            way = direction(way) * 5.0;
        }
        let multiplier = self.own.force_multipliers.get(self.current_target_id).copied().unwrap_or(1.0);
        let force = way * multiplier * speed_change_multiplier * seconds * self.own.force;
        moment.stage.scene.bodies[rig].shove(force, Push::Acceleration);
        if moment.is_guest() {
            return;
        }
        if distance(here, target) < 1.0 {
            self.in_range_counter += seconds;
            if self.in_range_counter > self.own.change_delay {
                (self.in_range_counter, self.counter) = (0.0, 0.0);
                self.current_target_id += 1;
                if self.current_target_id >= self.positions.len() {
                    self.current_target_id = 0;
                    self.own.can_play = false;
                }
            }
        }
    }

    fn set_new_position_index(&mut self, new_index: usize) {
        self.current_target_id = new_index;
    }

    fn get_data(&self) -> Option<State> {
        Some(State::Path { target: self.current_target_id })
    }

    fn set_data(&mut self, state: State, _: &mut Moment) {
        if let State::Path { target } = state
            && target != self.current_target_id
        {
            (self.current_target_id, self.in_range_counter, self.counter) = (target, 0.0, 0.0);
        }
    }
}

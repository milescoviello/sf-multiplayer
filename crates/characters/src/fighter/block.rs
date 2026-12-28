use sf_physics::Scene;
use sf_physics::math::Vec3;

use super::rig::{accelerate, angle_degrees};
use super::{Event, Fighter, Input};
use crate::anatomy::Limb;

const BETWEEN_BLOCKS: f32 = 0.3;

#[derive(Clone, Copy, Debug)]
pub struct Block {
    pub is_up: bool,
    pub since_start: f32,
    pub power: f32,
    since_last: f32,
    was_up: bool,
}

impl Default for Block {
    fn default() -> Self {
        Self { is_up: false, since_start: 1.0, power: 1.0, since_last: 0.0, was_up: false }
    }
}

impl Block {
    pub(super) fn lower(&mut self) {
        self.is_up = false;
    }

    pub(super) fn pass(&mut self, seconds: f32) {
        const LOST_PER_SECOND: f32 = 0.5;
        const WON_PER_SECOND: f32 = 0.3;
        const LOST_AT_THE_END: f32 = 0.3;
        const LEAST_POWER: f32 = 0.3;
        self.since_last += seconds;
        self.since_start += seconds;
        if self.is_up {
            self.power -= seconds * LOST_PER_SECOND;
        } else {
            self.power += seconds * WON_PER_SECOND;
            if self.was_up {
                self.power -= LOST_AT_THE_END;
            }
        }
        self.was_up = self.is_up;
        self.power = self.power.clamp(LEAST_POWER, 1.0);
    }
}

impl Fighter {
    pub(crate) fn guards_against(&self, toward: Vec3) -> bool {
        const DEGREES_PER_POWER: f32 = 40.0;
        angle_degrees(-self.aim.forward, toward) < self.block.power * DEGREES_PER_POWER
    }

    pub(super) fn guard(&mut self, input: &Input) {
        if !input.block_held {
            self.block.lower();
        } else if self.since_fallen > 0.0 {
            self.raise_the_block();
        }
        if self.since_fallen < 0.0 {
            self.block.lower();
        }
    }

    pub(super) fn raise_the_block(&mut self) {
        if !self.block.is_up && self.fists.since_attack >= 0.0 && self.block.since_last >= BETWEEN_BLOCKS {
            (self.block.since_last, self.block.since_start, self.block.is_up) = (0.0, 0.0, true);
            self.events.push(Event::BlockStarted);
            self.shakes.push(self.aim.forward * 0.02);
        }
    }

    pub(super) fn hold_the_hands_up(&self, scene: &mut Scene, seconds: f32) {
        const FORCE: f32 = 50_000.0;
        const BEHIND_THE_AIM: f32 = 0.2;
        if !self.block.is_up || self.held.is_some() {
            return;
        }
        let place = self.aim.at() - self.aim.forward * BEHIND_THE_AIM;
        for hand in [Limb::LeftHand, Limb::RightHand] {
            let hand = self.body(hand);
            let toward = place - scene.bodies[hand].center_to_world.position;
            accelerate(scene, hand, toward * FORCE * seconds);
        }
    }

    pub(super) fn slow_down_behind_the_block(&self, scene: &mut Scene) {
        const STILL_GROUNDED: f32 = 0.2;
        if self.block.is_up && self.held.is_none() && self.footing.since_grounded < STILL_GROUNDED {
            scene.bodies[self.body(Limb::Hip)].velocity *= 0.5;
        }
    }
}

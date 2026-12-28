use sf_physics::Scene;
use sf_physics::math::Vec3;
use sf_physics::script::{angle_degrees, direction};

use super::rig::{FORWARD, RIGHT, UP, accelerate, accelerate_spin};
use super::{Event, Fighter, Input};
use crate::anatomy::{Anatomy, Limb};
use crate::joint_animation::Push;

const STICK_MOVED: f32 = 0.05;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pace {
    pub is_walking: bool,
    pub left_side_forward: bool,
    since_a_step: f32,
}

impl Fighter {
    pub(super) fn walk(&mut self, anatomy: &Anatomy, input: &Input, scene: &mut Scene, seconds: f32) {
        let [across, _] = input.movement;
        if across.abs() > STICK_MOVED {
            self.go(anatomy, scene, across > 0.0, [across.abs(); 2], seconds);
            self.note_a_walk(across > 0.0);
        }
    }

    pub(super) fn go(
        &mut self,
        anatomy: &Anatomy,
        scene: &mut Scene,
        to_the_right: bool,
        [push, swing]: [f32; 2],
        seconds: f32,
    ) {
        self.looking_right = to_the_right;
        self.push_sideways(anatomy, scene, if to_the_right { -FORWARD } else { FORWARD }, push, seconds);
        self.swing_limbs(anatomy, scene, swing, seconds);
        self.pace.is_walking = true;
    }

    fn push_sideways(&self, anatomy: &Anatomy, scene: &mut Scene, toward: Vec3, strength: f32, seconds: f32) {
        if self.since_fallen < 0.0 {
            return;
        }
        let burden = self.armament(anatomy).map_or(1.0, |armament| armament.settings.movement_multiplier);
        let push = |force: f32| toward * force * burden * strength * seconds;
        for body in &self.bodies {
            accelerate(scene, *body, push(anatomy.movement.force_multiplier));
        }
        for (body, force) in &anatomy.moved {
            accelerate(scene, self.bodies[*body], push(*force));
        }
    }

    fn swing_limbs(&self, anatomy: &Anatomy, scene: &mut Scene, strength: f32, seconds: f32) {
        if self.since_fallen < 0.0 {
            return;
        }
        let hip = scene.bodies[self.body(Limb::Hip)].velocity;
        for (body, animation) in &anatomy.swings {
            let body = self.bodies[*body];
            for swing in &animation.swings {
                let backward = self.pace.left_side_forward == swing.is_left;
                let force = -if backward { swing.back } else { swing.forward };
                match swing.push {
                    Push::TurnsAroundItsRight => {
                        let axis = self.turned(scene, body, RIGHT);
                        accelerate_spin(scene, body, axis * seconds * strength * force);
                    }
                    Push::FollowsTheHip => accelerate(scene, body, direction(hip) * seconds * strength * force),
                }
            }
        }
    }

    pub(super) fn pace_the_legs(&mut self, anatomy: &Anatomy, scene: &Scene, seconds: f32) {
        const ON_THE_GROUND: f32 = 0.1;
        self.pace.since_a_step += seconds;
        let [right, left] = [Limb::RightLeg, Limb::LeftLeg].map(|leg| self.turned(scene, self.body(leg), UP));
        let steps = &anatomy.steps;
        let wide = angle_degrees(right, left) > steps.leg_angle && self.pace.since_a_step > steps.switch_time;
        if wide && self.footing.since_grounded < ON_THE_GROUND && self.pace.is_walking {
            self.pace.left_side_forward = !self.pace.left_side_forward;
            self.pace.since_a_step = 0.0;
            self.events.push(Event::Stepped);
        }
    }
}

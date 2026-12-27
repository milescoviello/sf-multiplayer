use sf_physics::Scene;
use sf_physics::math::{Transform, Vec3, vec3};

use super::Fighter;
use super::brawl::knock;
use super::rig::{accelerate, change_velocity, direction};
use crate::anatomy::{Anatomy, Limb};

const LEFT: u8 = 1;
const RIGHT: u8 = 2;
const WALL_JUMP: u8 = 4;
const GROUND_JUMP: u8 = 8;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Stance {
    #[default]
    Idle,
    Attacks,
    Blocks,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Report {
    pub aim: [f32; 2],
    pub stick_up: f32,
    pub movement: u8,
    pub stance: Stance,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PushKind {
    Force,
    Impulse,
    VelocityChange,
    Acceleration,
}

impl PushKind {
    pub fn to_unity(self) -> u8 {
        match self {
            Self::Force => 0,
            Self::Impulse => 1,
            Self::VelocityChange => 2,
            Self::Acceleration => 5,
        }
    }

    pub fn of_unity(mode: u8) -> Option<Self> {
        Some(match mode {
            0 => Self::Force,
            1 => Self::Impulse,
            2 => Self::VelocityChange,
            5 => Self::Acceleration,
            _ => return None,
        })
    }
}

impl Fighter {
    pub fn is_moved_elsewhere(&self) -> bool {
        self.report.is_some()
    }

    pub fn hear(&mut self, report: Report) {
        let [up, across] = report.aim;
        let toward = direction(vec3(0.0, up, across));
        if toward.magnitude_squared() > 0.0 {
            self.aim.forward = toward;
        }
        match report.stance {
            Stance::Idle => self.block.lower(),
            Stance::Attacks => {
                self.block.lower();
                self.attack();
            }
            Stance::Blocks => self.raise_the_block(),
        }
        self.report = Some(report);
    }

    pub(super) fn act_as_told(&mut self, anatomy: &Anatomy, report: &Report, scene: &mut Scene, seconds: f32) {
        const PUSH: f32 = 0.6;
        const DUCKS: f32 = -0.5;
        let is_told = |flag: u8| report.movement & flag != 0;
        for (flag, off_a_wall) in [(WALL_JUMP, true), (GROUND_JUMP, false)] {
            if is_told(flag) {
                self.jump_as_told(anatomy, scene, off_a_wall);
            }
        }
        let push = if report.stick_up < DUCKS { 0.0 } else { PUSH };
        for (flag, to_the_right) in [(LEFT, false), (RIGHT, true)] {
            if is_told(flag) {
                self.go(anatomy, scene, to_the_right, [push, 1.0], seconds);
            }
        }
    }

    /// The game sends the place a twentieth of a second ahead, and every movement since the last update once.
    pub fn tell(&mut self, scene: &Scene) -> (Vec3, Report) {
        const AHEAD_SECONDS: f32 = 0.05;
        let hip = scene.bodies[self.body(Limb::Hip)].velocity;
        let stance = match (self.block.is_up, std::mem::take(&mut self.has_attacked)) {
            (true, _) => Stance::Blocks,
            (false, true) => Stance::Attacks,
            (false, false) => Stance::Idle,
        };
        let report = Report {
            aim: [self.aim.forward.y, self.aim.forward.z],
            stick_up: self.input.movement[1],
            movement: std::mem::take(&mut self.moved),
            stance,
        };
        (self.middle(scene) + hip * AHEAD_SECONDS, report)
    }

    pub(super) fn note_a_walk(&mut self, to_the_right: bool) {
        self.moved |= if to_the_right { RIGHT } else { LEFT };
    }

    pub(super) fn note_a_jump(&mut self, off_a_wall: bool) {
        self.moved = if off_a_wall { WALL_JUMP } else { GROUND_JUMP };
    }

    pub fn middle(&self, scene: &Scene) -> Vec3 {
        let sum = self.bodies.iter().fold(Vec3::ZERO, |sum, body| sum + scene.bodies[*body].pose().position);
        sum * (1.0 / self.bodies.len() as f32)
    }

    pub fn shift(&mut self, scene: &mut Scene, by: Vec3) {
        for body in &self.bodies {
            let pose = scene.bodies[*body].pose();
            scene.place(*body, &Transform { position: pose.position + by, ..pose });
        }
        self.aim.at += by;
    }

    pub fn stop_acting(&mut self) {
        self.block.lower();
        if let Some(report) = &mut self.report {
            (report.movement, report.stance) = (0, Stance::Idle);
        }
    }

    pub fn carry_to(&mut self, scene: &mut Scene, place: Vec3) {
        const ABOVE_THE_PLACE: Vec3 = Vec3 { x: 0.0, y: 1.0, z: 0.0 };
        let hip = scene.bodies[self.body(Limb::Hip)].pose().position;
        self.shift(scene, place + ABOVE_THE_PLACE - hip);
        for body in &self.bodies {
            (scene.bodies[*body].velocity, scene.bodies[*body].spin) = (Vec3::ZERO, Vec3::ZERO);
        }
    }

    pub fn push(&self, scene: &mut Scene, limb: Limb, force: Vec3, kind: PushKind) {
        let body = self.bodies[limb as usize];
        match kind {
            PushKind::Force => scene.bodies[body].add_force(force),
            PushKind::Impulse => knock(scene, body, force),
            PushKind::VelocityChange => change_velocity(scene, body, force),
            PushKind::Acceleration => accelerate(scene, body, force),
        }
    }
}

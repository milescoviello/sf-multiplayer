use sf_physics::math::Vec3;
use sf_physics::{BodyId, Scene};

use super::rig::{UP, angle_degrees, length, position};

const STEEPEST_GROUND_DEGREES: f32 = 75.0;
const STEEPEST_WALL_DEGREES: f32 = 95.0;
const JUST_JUMPED: f32 = 0.2;
const UNTOUCHABLE_LAYERS: [u8; 2] = [26, 27];

#[derive(Clone, Copy, Debug, Default)]
pub struct GroundCheck {
    is_grounded: bool,
    just_touched: bool,
    at: Vec3,
}

#[derive(Clone, Debug)]
pub struct Footing {
    checks: Vec<GroundCheck>,
    pub is_grounded: bool,
    pub since_grounded: f32,
    pub since_wall: f32,
    pub since_jumped: f32,
    pub wall_normal: Vec3,
    pub head_to_ground: f32,
}

impl Footing {
    pub fn new(bodies: usize, since_wall: f32) -> Self {
        Self {
            checks: vec![GroundCheck::default(); bodies],
            is_grounded: false,
            since_grounded: 0.0,
            since_wall,
            since_jumped: 0.0,
            wall_normal: Vec3::ZERO,
            head_to_ground: 0.0,
        }
    }

    pub fn fixed_step(&mut self, scene: &Scene, head: BodyId, seconds: f32) -> Option<Vec3> {
        const HARD_LANDING_AFTER: f32 = 0.4;
        let at = self.look_for_ground(position(scene, head));
        self.since_jumped += seconds;
        self.since_wall += seconds;
        let landed_at = at.filter(|_| self.is_grounded && self.since_grounded > HARD_LANDING_AFTER);
        self.since_grounded = if self.is_grounded { 0.0 } else { self.since_grounded + seconds };
        landed_at
    }

    fn look_for_ground(&mut self, head: Vec3) -> Option<Vec3> {
        let mut nearest = None;
        self.is_grounded = false;
        for check in self.checks.iter().filter(|check| check.is_grounded) {
            let distance = length(head - check.at);
            if distance < self.head_to_ground || !self.is_grounded {
                self.head_to_ground = distance;
                nearest = Some(check.at);
            }
            if self.since_jumped > JUST_JUMPED {
                self.is_grounded = true;
            }
        }
        nearest
    }

    pub fn forget_old_touches(&mut self) {
        for check in &mut self.checks {
            check.is_grounded = std::mem::take(&mut check.just_touched);
        }
    }

    pub fn touch(&mut self, body: usize, normal: Vec3, at: Vec3) {
        let slope = angle_degrees(UP, normal);
        if slope > STEEPEST_WALL_DEGREES {
            return;
        }
        if slope > STEEPEST_GROUND_DEGREES {
            (self.since_wall, self.wall_normal) = (0.0, normal);
        } else {
            self.checks[body] = GroundCheck { is_grounded: true, just_touched: true, at };
        }
    }

    pub fn can_stand_on(layer: u8) -> bool {
        !UNTOUCHABLE_LAYERS.contains(&layer)
    }
}

use crate::body::Body;
use crate::math::{Vec3, vec3};

pub type BodyId = usize;

#[derive(Clone, Copy, Debug)]
pub struct Settings {
    pub gravity: Vec3,
    pub step_seconds: f32,
    pub bounce_threshold: f32,
    pub sleep_threshold: f32,
    pub contact_offset: f32,
    pub position_iterations: u8,
    pub velocity_iterations: u8,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            gravity: vec3(0.0, -20.0, 0.0),
            step_seconds: 1.0 / 60.0,
            bounce_threshold: 2.0,
            sleep_threshold: 0.005,
            contact_offset: 0.01,
            position_iterations: 6,
            velocity_iterations: 1,
        }
    }
}

pub struct Scene {
    pub settings: Settings,
    pub bodies: Vec<Body>,
}

impl Scene {
    pub fn new(settings: Settings) -> Self {
        Self { settings, bodies: vec![] }
    }

    pub fn add(&mut self, body: Body) -> BodyId {
        self.bodies.push(body);
        self.bodies.len() - 1
    }

    pub fn step(&mut self) {
        let Settings { gravity, step_seconds, .. } = self.settings;
        for body in &mut self.bodies {
            body.apply_forces(gravity, step_seconds);
            body.advance(body.velocity, body.spin, step_seconds);
        }
    }
}

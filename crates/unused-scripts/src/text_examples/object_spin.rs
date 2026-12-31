use sf_physics::math::{Vec3, vec3};
use sf_physics::script::{product, turn_turn};
use sf_runtime::math::{cos, sin};

use super::color::{Tone, color_of};
use super::engine::Engine;
use super::place::Place;
use super::text_info::Color;

const BLACK: Tone = [0.0, 0.0, 0.0, 1.0];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MotionType {
    #[default]
    Rotation,
    BackAndForth,
    Translation,
}

#[derive(Clone, Debug)]
pub struct ObjectSpin {
    pub spin_speed: f32,
    pub rotation_range: i32,
    pub motion: MotionType,
    time: f32,
    previous_position: Vec3,
    initial_rotation: Vec3,
    initial_position: Vec3,
    light_color: Color,
    frames: i32,
}

impl Default for ObjectSpin {
    fn default() -> Self {
        Self {
            spin_speed: 5.0,
            rotation_range: 15,
            motion: MotionType::default(),
            time: 0.0,
            previous_position: Vec3::ZERO,
            initial_rotation: Vec3::ZERO,
            initial_position: Vec3::ZERO,
            light_color: [0; 4],
            frames: 0,
        }
    }
}

impl ObjectSpin {
    pub fn awake(&mut self, place: &Place, light: Option<Tone>, engine: &impl Engine) {
        self.initial_rotation = engine.degrees_of(place.rotation);
        self.initial_position = place.position;
        self.light_color = color_of(light.unwrap_or(BLACK));
    }

    pub fn light_color(&self) -> Color {
        self.light_color
    }

    pub fn previous_position(&self) -> Vec3 {
        self.previous_position
    }

    pub fn frames(&self) -> i32 {
        self.frames
    }

    pub fn update(&mut self, place: &mut Place, engine: &impl Engine) {
        let further = product([self.spin_speed, engine.delta_time()]);
        if self.motion == MotionType::Rotation {
            let turn = engine.turned_by_degrees(vec3(0.0, further as f32, 0.0));
            place.turn_to(turn_turn(place.rotation, turn));
            return;
        }
        self.time = (f64::from(self.time) + further) as f32;
        if self.motion == MotionType::BackAndForth {
            let swing = f64::from(sin(f64::from(self.time)) as f32) * f64::from(self.rotation_range);
            let y = (swing + f64::from(self.initial_rotation.y)) as f32;
            place.turn_to(engine.turned_by_degrees(vec3(self.initial_rotation.x, y, self.initial_rotation.z)));
            return;
        }
        let x = 15.0 * cos(f64::from(product([self.time, 0.95]) as f32)) as f32;
        place.position = self.initial_position + vec3(x, 0.0, 10.0);
        self.previous_position = place.position;
        self.frames = self.frames.wrapping_add(1);
    }
}

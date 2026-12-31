use std::cmp::Ordering;

use sf_incontrol::KeyCode;
use sf_physics::math::{Vec3, vec3};

use crate::input::Input;
use crate::scene::{Scene, Thing};

pub const DEFAULT_MAP_SIZE: f32 = 10.0;
pub const MAX_MAP_SIZE: f32 = 15.0;
pub const MIN_MAP_SIZE: f32 = 5.0;

const DRAG: f32 = 0.6;
const SPRING: f32 = 0.3;

#[derive(Clone, Debug)]
pub struct MapSizeHandler {
    pub map_size: f32,
    pub map_size_frame: Thing,
    default_map_size: f32,
    current_map_size: f32,
    map_size_velocity: f32,
    hard: bool,
    extra_size: f32,
}

fn all(size: f32) -> Vec3 {
    vec3(size, size, size)
}

impl MapSizeHandler {
    pub fn new(map_size: f32, map_size_frame: Thing) -> Self {
        Self {
            map_size,
            map_size_frame,
            default_map_size: 0.0,
            current_map_size: DEFAULT_MAP_SIZE,
            map_size_velocity: 0.0,
            hard: false,
            extra_size: 0.0,
        }
    }

    pub fn get_map_scale(&self) -> f32 {
        self.map_size / MAX_MAP_SIZE
    }

    pub fn start(&mut self) {
        self.default_map_size = self.map_size;
    }

    pub fn fixed_update(&mut self, scene: &mut impl Scene) {
        let [size, extra, current, velocity, spring, drag] =
            [self.map_size, self.extra_size, self.current_map_size, self.map_size_velocity, SPRING, DRAG]
                .map(f64::from);
        let pulled = (velocity + (size + extra - current) * spring) as f32;
        self.map_size_velocity = (f64::from(pulled) * drag) as f32;
        self.current_map_size += self.map_size_velocity;
        if self.hard {
            self.current_map_size = self.map_size;
        }
        scene.set_local_scale(self.map_size_frame, all(self.current_map_size));
    }

    pub fn update(&mut self, is_play_testing: bool, input: &impl Input, scene: &mut impl Scene) {
        if is_play_testing {
            self.extra_size = 0.5;
            return;
        }
        self.extra_size = 0.0;
        if input.key_down(KeyCode::H) {
            self.hard = !self.hard;
        }
        let scrolled = input.axis("Mouse ScrollWheel");
        let size = (f64::from(self.map_size) - f64::from(scrolled) * 10.0) as f32;
        self.map_size_velocity -= scrolled;
        let size = sf_physics::script::clamp(size, MIN_MAP_SIZE, MAX_MAP_SIZE);
        if size.partial_cmp(&self.map_size) == Some(Ordering::Equal) {
            return;
        }
        self.map_size = size;
        if self.map_size > self.default_map_size {
            self.scale_the_backgrounds(scene);
        }
    }

    fn scale_the_backgrounds(&self, scene: &mut impl Scene) {
        for (background, start_scale) in scene.backgrounds() {
            self.scale_me(background, start_scale, scene);
        }
    }

    pub fn scale_me(&self, background: Thing, start_scale: Vec3, scene: &mut impl Scene) {
        let scaled = (start_scale * self.map_size).to_array().map(|part| part / self.default_map_size);
        scene.set_local_scale(background, Vec3::from_array(scaled));
    }

    pub fn load_size(&mut self, size: f32, scene: &mut impl Scene) {
        self.map_size = size;
        scene.set_local_scale(self.map_size_frame, all(size));
        self.scale_the_backgrounds(scene);
    }
}

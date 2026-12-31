use sf_physics::math::{Vec3, vec3};
use sf_physics::script::{clamp, length};

use super::engine::Engine;
use super::mathf::smooth_damp;
use super::place::Place;

const LEFT: usize = 0;
const RIGHT: usize = 1;
const MIDDLE: usize = 2;
const A_LITTLE: f32 = 0.01;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum CameraModes {
    #[default]
    Follow,
    Isometric,
    Free,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    pub position: [f32; 2],
    pub delta_position: [f32; 2],
    pub has_moved: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Target(pub usize);

#[derive(Clone, Debug, Default)]
pub struct Input {
    pub mouse_scroll_wheel: f32,
    pub mouse: [f32; 2],
    pub mouse_buttons: [bool; 3],
    pub holds_shift: bool,
    pub went_down: Vec<char>,
    pub touches: Vec<Touch>,
    pub under_the_mouse: Option<Target>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Application {
    pub target_frame_rate: i32,
    pub simulate_mouse_with_touches: bool,
}

#[derive(Clone, Debug)]
pub struct CameraController {
    pub camera_target: Option<Target>,
    pub follow_distance: f32,
    pub max_follow_distance: f32,
    pub min_follow_distance: f32,
    pub elevation_angle: f32,
    pub max_elevation_angle: f32,
    pub min_elevation_angle: f32,
    pub orbital_angle: f32,
    pub camera_mode: CameraModes,
    pub movement_smoothing: bool,
    pub rotation_smoothing: bool,
    pub movement_smoothing_value: f32,
    pub rotation_smoothing_value: f32,
    pub move_sensitivity: f32,
    dummy_target: Option<Target>,
    previous_smoothing: bool,
    current_velocity: Vec3,
    desired_position: Vec3,
    mouse: [f32; 2],
    move_vector: Vec3,
    mouse_wheel: f32,
}

impl Default for CameraController {
    fn default() -> Self {
        Self {
            camera_target: None,
            follow_distance: 30.0,
            max_follow_distance: 100.0,
            min_follow_distance: 2.0,
            elevation_angle: 30.0,
            max_elevation_angle: 85.0,
            min_elevation_angle: 0.0,
            orbital_angle: 0.0,
            camera_mode: CameraModes::Follow,
            movement_smoothing: true,
            rotation_smoothing: false,
            movement_smoothing_value: 25.0,
            rotation_smoothing_value: 5.0,
            move_sensitivity: 2.0,
            dummy_target: None,
            previous_smoothing: false,
            current_velocity: Vec3::ZERO,
            desired_position: Vec3::ZERO,
            mouse: [0.0; 2],
            move_vector: Vec3::ZERO,
            mouse_wheel: 0.0,
        }
    }
}

fn create(targets: &mut Vec<Place>, place: Place) -> Target {
    targets.push(place);
    Target(targets.len() - 1)
}

impl CameraController {
    pub fn awake(&mut self, v_sync_count: i32, is_a_phone: bool) -> Application {
        self.previous_smoothing = self.movement_smoothing;
        let target_frame_rate = if v_sync_count > 0 { 60 } else { -1 };
        Application { target_frame_rate, simulate_mouse_with_touches: !is_a_phone }
    }

    pub fn start(&mut self, targets: &mut Vec<Place>) {
        if self.camera_target.is_none() {
            self.dummy_target = Some(create(targets, Place::default()));
            self.camera_target = self.dummy_target;
        }
    }

    pub fn move_vector(&self) -> Vec3 {
        self.move_vector
    }

    pub fn late_update(&mut self, own: &mut Place, targets: &mut Vec<Place>, input: &Input, engine: &impl Engine) {
        self.get_player_input(own, targets, input, engine);
        let Some(target) = self.camera_target.map(|Target(index)| targets[index]) else { return };
        let turn = engine.turned_by_degrees(vec3(self.elevation_angle, self.orbital_angle, 0.0));
        let behind = sf_physics::script::turn_vector(turn, vec3(0.0, 0.0, -self.follow_distance));
        match self.camera_mode {
            CameraModes::Isometric => self.desired_position = target.position + behind,
            CameraModes::Follow => {
                self.desired_position = target.position + engine.turned(target.rotation, behind);
            }
            CameraModes::Free => {}
        }
        own.position = if self.movement_smoothing {
            let seconds = self.movement_smoothing_value * engine.fixed_delta_time();
            let velocity = &mut self.current_velocity;
            smooth_damp(own.position, self.desired_position, velocity, seconds, engine.delta_time())
        } else {
            self.desired_position
        };
        let toward = engine.looking_along(target.position - own.position);
        own.turn_to(if self.rotation_smoothing {
            engine.between(own.rotation, toward, self.rotation_smoothing_value * engine.delta_time())
        } else {
            toward
        });
    }

    fn get_player_input(&mut self, own: &Place, targets: &mut Vec<Place>, input: &Input, engine: &impl Engine) {
        self.move_vector = Vec3::ZERO;
        self.mouse_wheel = input.mouse_scroll_wheel;
        if input.holds_shift || !input.touches.is_empty() {
            self.mouse_wheel *= 10.0;
            self.choose_the_mode(input);
            self.turn_with_the_mouse(input);
            self.turn_with_a_finger(input);
            self.pick_a_target(input);
            self.move_the_target(own, targets, input, engine);
        }
        if let [touch, other] = input.touches[..] {
            let before = distance(earlier(&touch), earlier(&other));
            let closer = before - distance(touch.position, other.position);
            if is_moved(closer) {
                self.follow(f64::from(self.follow_distance) + f64::from(closer) * 0.25);
            }
        }
        if is_moved(self.mouse_wheel) {
            self.follow(f64::from(self.follow_distance) - f64::from(self.mouse_wheel) * 5.0);
        }
    }

    fn follow(&mut self, distance: f64) {
        self.follow_distance = clamp(distance as f32, self.min_follow_distance, self.max_follow_distance);
    }

    fn choose_the_mode(&mut self, input: &Input) {
        if input.went_down.contains(&'i') {
            self.camera_mode = CameraModes::Isometric;
        }
        if input.went_down.contains(&'f') {
            self.camera_mode = CameraModes::Follow;
        }
        if input.went_down.contains(&'s') {
            self.movement_smoothing = !self.movement_smoothing;
        }
    }

    fn turn_with_the_mouse(&mut self, input: &Input) {
        if input.mouse_buttons[RIGHT] {
            self.mouse = input.mouse;
            self.turn(self.mouse, self.move_sensitivity);
        }
    }

    fn turn_with_a_finger(&mut self, input: &Input) {
        if let [Touch { delta_position, has_moved: true, .. }] = input.touches[..] {
            self.turn(delta_position, 0.1);
        }
    }

    fn turn(&mut self, [x, y]: [f32; 2], sensitivity: f32) {
        let part = |own: f32| f64::from(own) * f64::from(sensitivity);
        if is_moved(y) {
            let angle = (f64::from(self.elevation_angle) - part(y)) as f32;
            self.elevation_angle = clamp(angle, self.min_elevation_angle, self.max_elevation_angle);
        }
        if is_moved(x) {
            self.orbital_angle = (f64::from(self.orbital_angle) + part(x)) as f32;
            if self.orbital_angle > 360.0 {
                self.orbital_angle -= 360.0;
            }
            if self.orbital_angle < 0.0 {
                self.orbital_angle += 360.0;
            }
        }
    }

    fn pick_a_target(&mut self, input: &Input) {
        if input.mouse_buttons[LEFT] && input.under_the_mouse.is_some() {
            self.orbital_angle = 0.0;
            if input.under_the_mouse != self.camera_target {
                self.camera_target = input.under_the_mouse;
                self.movement_smoothing = self.previous_smoothing;
            }
        }
    }

    fn move_the_target(&mut self, own: &Place, targets: &mut Vec<Place>, input: &Input, engine: &impl Engine) {
        if !input.mouse_buttons[MIDDLE] {
            return;
        }
        let Some(Target(followed)) = self.camera_target else { return };
        if self.dummy_target.is_none() || self.dummy_target != self.camera_target {
            let place = targets[followed];
            let Target(dummy) = *self.dummy_target.get_or_insert_with(|| create(targets, place));
            targets[dummy].position = place.position;
            targets[dummy].turn_to(place.rotation);
            self.camera_target = self.dummy_target;
            self.previous_smoothing = self.movement_smoothing;
            self.movement_smoothing = false;
        }
        self.mouse = input.mouse;
        self.move_vector = engine.turned(own.rotation, vec3(self.mouse[0], self.mouse[1], 0.0));
        if let Some(Target(dummy)) = self.dummy_target {
            targets[dummy].position += self.move_vector.map(|part| -part);
        }
    }
}

fn is_moved(by: f32) -> bool {
    by > A_LITTLE || by < -A_LITTLE
}

fn earlier(touch: &Touch) -> [f32; 2] {
    [touch.position[0] - touch.delta_position[0], touch.position[1] - touch.delta_position[1]]
}

fn distance([x, y]: [f32; 2], [other_x, other_y]: [f32; 2]) -> f32 {
    length(vec3(x - other_x, y - other_y, 0.0))
}

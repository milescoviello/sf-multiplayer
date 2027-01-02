use sf_physics::math::{Transform, Vec3, vec3};
use sf_physics::script::{product, turn_turn, turn_vector};
use sf_physics::unity::{Local, from_euler_degrees, stored_rotation};

use super::{Color, Rect};
use crate::ultimate_fracturing::chunks::chunk::{RayHit, chunk_raycast};
use crate::ultimate_fracturing::chunks::fractured_object::{Blast, FracturedObject, Surroundings};
use crate::ultimate_fracturing::die_timer::DieTimer;
use crate::ultimate_fracturing::engine::Vec2;

const FORWARD: Vec3 = vec3(0.0, 0.0, 1.0);
const UP: Vec3 = vec3(0.0, 1.0, 0.0);
const RADIANS_IN_A_DEGREE: f32 = 0.017_453_292;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    ShootObjects,
    ExplodeRaycast,
}

#[derive(Clone, Copy, Debug)]
pub struct Weapon {
    pub local: Local,
    pub is_drawn: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Shot {
    pub position: Vec3,
    pub scale: Vec3,
    pub mass: f32,
    pub solver_iterations: i32,
    pub velocity_change: Vec3,
    pub die_timer: DieTimer,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Pressed {
    pub w: bool,
    pub space: bool,
    pub left_button: bool,
    pub left_button_went_down: bool,
    pub mouse_position: Vec2,
}

pub trait Outside: Surroundings {
    fn play_clip_at_point(&mut self, clip: usize, at: Vec3, volume: f32);
    fn shoot(&mut self, shot: Shot);
    fn raycast(&mut self, from: Vec3, toward: Vec3) -> Option<(RayHit, Vec3)>;
    fn rotate_around_internal(&mut self, axis: Vec3, radians: f32);
}

pub trait Gui {
    fn screen(&self) -> [i32; 2];
    fn color(&self) -> Color;
    fn set_color(&mut self, color: Color);
    fn draw_texture(&mut self, at: Rect);
}

#[derive(Clone, Debug)]
pub struct UltimateFracturingFPS {
    pub shoot_mode: Mode,
    pub mouse_speed: f32,
    pub hud_size: f32,
    pub hud_color_normal: Color,
    pub hud_color_raycast: Color,
    pub weapon: Option<Weapon>,
    pub audio_weapon_shot: Option<usize>,
    pub weapon_shot_volume: f32,
    pub explosion_force: f32,
    pub explosion_radius: f32,
    pub recoil_duration: f32,
    pub recoil_intensity: f32,
    pub has_an_object_to_shoot: bool,
    pub initial_object_speed: f32,
    pub object_scale: f32,
    pub object_mass: f32,
    pub object_life: f32,
    pub local: Local,
    mouse_position: Vec2,
    raycast_found: bool,
    recoil_timer: f32,
    initial_weapon: Transform,
}

impl Default for UltimateFracturingFPS {
    fn default() -> Self {
        Self {
            shoot_mode: Mode::ExplodeRaycast,
            mouse_speed: 0.3,
            hud_size: 0.03,
            hud_color_normal: [0.0; 4],
            hud_color_raycast: [0.0; 4],
            weapon: None,
            audio_weapon_shot: None,
            weapon_shot_volume: 1.0,
            explosion_force: 1.0,
            explosion_radius: 0.4,
            recoil_duration: 0.2,
            recoil_intensity: 0.05,
            has_an_object_to_shoot: false,
            initial_object_speed: 1.0,
            object_scale: 1.0,
            object_mass: 1.0,
            object_life: 10.0,
            local: Local { position: Vec3::ZERO, rotation: Transform::IDENTITY.rotation, scale: vec3(1.0, 1.0, 1.0) },
            mouse_position: [0.0; 2],
            raycast_found: false,
            recoil_timer: 0.0,
            initial_weapon: Transform::IDENTITY,
        }
    }
}

impl UltimateFracturingFPS {
    pub fn start(&mut self, mouse_position: Vec2) {
        (self.mouse_position, self.raycast_found, self.recoil_timer) = (mouse_position, false, 0.0);
        if let Some(Weapon { local, .. }) = self.weapon {
            self.initial_weapon = Transform { position: local.position, rotation: local.rotation };
        }
    }

    pub fn on_gui(&self, gui: &mut impl Gui) {
        let color = gui.color();
        if self.shoot_mode == Mode::ExplodeRaycast {
            let [width, height] = gui.screen();
            let half = (product([width as f32, self.hud_size, 0.5]) as f32).round_ties_even() as i32;
            gui.set_color(if self.raycast_found { self.hud_color_raycast } else { self.hud_color_normal });
            gui.draw_texture([width / 2 - half, height / 2 - half, half * 2, half * 2].map(|own| own as f32));
            gui.set_color(color);
        }
        gui.set_color(color);
    }

    pub fn update(
        &mut self,
        pressed: Pressed,
        delta_time: f32,
        target: &mut FracturedObject,
        outside: &mut impl Outside,
    ) {
        if pressed.w {
            let explodes = self.shoot_mode == Mode::ExplodeRaycast;
            self.shoot_mode = if explodes { Mode::ShootObjects } else { Mode::ExplodeRaycast };
        }
        match self.shoot_mode {
            Mode::ShootObjects => self.shoot_objects(pressed.space, outside),
            Mode::ExplodeRaycast => self.explode_raycast(pressed.space, target, outside),
        }
        self.recoil(delta_time);
        if pressed.left_button && !pressed.left_button_went_down {
            self.look_around(pressed.mouse_position, outside);
        }
        self.mouse_position = pressed.mouse_position;
    }

    fn forward(&self) -> Vec3 {
        turn_vector(self.local.rotation, FORWARD)
    }

    fn shoot_objects(&mut self, shoots: bool, outside: &mut impl Outside) {
        if !self.has_an_object_to_shoot {
            return;
        }
        if let Some(weapon) = &mut self.weapon {
            weapon.is_drawn = false;
        }
        if shoots {
            outside.shoot(Shot {
                position: self.local.position,
                scale: vec3(self.object_scale, self.object_scale, self.object_scale),
                mass: self.object_mass,
                solver_iterations: 255,
                velocity_change: self.forward() * self.initial_object_speed,
                die_timer: DieTimer::after(self.object_life),
            });
        }
    }

    fn explode_raycast(&mut self, shoots: bool, target: &mut FracturedObject, outside: &mut impl Outside) {
        if let Some(weapon) = &mut self.weapon {
            weapon.is_drawn = true;
        }
        if shoots {
            self.recoil_timer = self.recoil_duration;
            if let Some(clip) = self.audio_weapon_shot {
                outside.play_clip_at_point(clip, self.local.position, self.weapon_shot_volume);
            }
        }
        let hit = outside.raycast(self.local.position, self.forward());
        let chunk = chunk_raycast(hit.map(|(hit, _)| hit));
        self.raycast_found = chunk.is_some();
        if let Some((chunk, (_, position))) = chunk.zip(hit).filter(|_| shoots) {
            target.impact(chunk, Blast { position, force: self.explosion_force }, self.explosion_radius, true, outside);
        }
    }

    fn recoil(&mut self, delta_time: f32) {
        let Transform { position, rotation } = self.initial_weapon;
        if self.recoil_timer <= 0.0 {
            if let Some(Weapon { local, .. }) = &mut self.weapon {
                (local.position, local.rotation) = (position, stored_rotation(rotation));
            }
            return;
        }
        let share = f64::from(self.recoil_timer) / f64::from(self.recoil_duration);
        let intensity = f64::from(self.recoil_intensity);
        if let Some(Weapon { local, .. }) = &mut self.weapon {
            let back = (-share * intensity) as f32;
            let degrees = (share * 360.0 * intensity * f64::from(0.1_f32)) as f32;
            local.position = position + vec3(0.0, 0.0, back);
            local.rotation = stored_rotation(turn_turn(rotation, from_euler_degrees([degrees, 0.0, 0.0])));
        }
        self.recoil_timer -= delta_time;
    }

    fn look_around(&mut self, [x, y]: Vec2, outside: &mut impl Outside) {
        let [last_x, last_y] = self.mouse_position;
        let speed = f64::from(self.mouse_speed);
        let up = (-(f64::from(y) - f64::from(last_y)) * speed) as f32;
        let along = ((f64::from(x) - f64::from(last_x)) * speed) as f32;
        let turn = from_euler_degrees([up, 0.0, 0.0]);
        self.local.rotation = stored_rotation(turn_turn(self.local.rotation, turn));
        outside.rotate_around_internal(UP, product([along, RADIANS_IN_A_DEGREE]) as f32);
    }
}

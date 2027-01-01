use sf_physics::math::{Vec3, vec3};

use super::{Outside, World};
use crate::scene::{Ray, Thing};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub half_height: f32,
    pub view: [f32; 4],
    pub near: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PixelRect {
    pub from: [f32; 2],
    pub size: [f32; 2],
}

impl Camera {
    pub fn pixels(&self, screen: [i32; 2]) -> PixelRect {
        let [x, y, width, height] = self.view;
        let side = |from: f32, size: f32, whole: i32| {
            let (low, high) = (from.clamp(0.0, 1.0), (from + size).clamp(0.0, 1.0));
            (low * whole as f32, (high - low) * whole as f32)
        };
        let ((left, width), (low, height)) = (side(x, width, screen[0]), side(y, height, screen[1]));
        PixelRect { from: [left, low], size: [width, height] }
    }

    pub fn aspect(&self, screen: [i32; 2]) -> f32 {
        let [width, height] = self.pixels(screen).size;
        width / height
    }
}

impl<O: Outside> World<O> {
    pub fn hang_a_camera(&mut self, thing: Thing, camera: Camera, is_the_main_one: bool) {
        self.cameras.insert(thing, camera);
        if is_the_main_one {
            self.main_camera = Some(thing);
        }
    }

    pub fn camera(&self, thing: Thing) -> &Camera {
        let camera = self.cameras.get(&thing);
        camera.unwrap_or_else(|| panic!("{} is no camera", self.own(thing).name))
    }

    pub(super) fn camera_mut(&mut self, thing: Thing) -> &mut Camera {
        let name = &self.things[thing.0 as usize].name;
        self.cameras.get_mut(&thing).unwrap_or_else(|| panic!("{name} is no camera"))
    }

    fn main_camera(&self) -> (Thing, &Camera) {
        let thing = self.main_camera.unwrap_or_else(|| panic!("the scene has no main camera"));
        (thing, self.camera(thing))
    }

    pub(super) fn seen_at(&self, at: Vec3) -> Vec3 {
        let PixelRect { from, size } = self.main_camera().1.pixels(self.screen);
        vec3((at.x - from[0]) / size[0], (at.y - from[1]) / size[1], at.z)
    }

    pub(super) fn shown_at(&self, at: Vec3) -> Vec3 {
        let (thing, camera) = self.main_camera();
        let across = (at.x - 0.5) * 2.0 * camera.half_height * camera.aspect(self.screen);
        self.object(thing).point(vec3(across, (at.y - 0.5) * 2.0 * camera.half_height, at.z))
    }

    pub(super) fn drawn_at(&self, at: Vec3) -> Vec3 {
        let (thing, camera) = self.main_camera();
        let seen = self.object(thing).inverse_point(at);
        let PixelRect { from, size } = camera.pixels(self.screen);
        let share = |part: f32, half: f32| part / half * 0.5 + 0.5;
        let across = share(seen.x, camera.half_height * camera.aspect(self.screen));
        vec3(from[0] + across * size[0], from[1] + share(seen.y, camera.half_height) * size[1], seen.z)
    }

    pub(super) fn ray_through_the_screen(&self, at: Vec3) -> Ray {
        let (thing, camera) = self.main_camera();
        let seen = self.seen_at(vec3(at.x, at.y, camera.near));
        let direction = self.object(thing).turned(vec3(0.0, 0.0, 1.0));
        Ray { origin: self.shown_at(seen), direction }
    }
}

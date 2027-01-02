use sf_physics::math::{Vec3, vec3};

use super::matrices::Sight;
use super::{Outside, PartKind, World};
use crate::scene::{Ray, Thing};

pub struct Eye {
    sight: Sight,
    near: f32,
}

impl Eye {
    pub fn ray_through(&self, at: Vec3) -> Ray {
        let origin = self.sight.behind_the_screen(vec3(at.x, at.y, self.near));
        Ray { origin, direction: self.sight.direction() }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Camera {
    pub half_height: f32,
    pub view: [f32; 4],
    pub near: f32,
    pub far: f32,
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
            let whole = whole as f32;
            let (first, last) = (whole * from, whole * from + whole * size);
            let first = first.max(0.0);
            (first, (last.min(whole) - first).max(0.0))
        };
        let ((left, width), (low, height)) = (side(x, width, screen[0]), side(y, height, screen[1]));
        PixelRect { from: [left, low], size: [width, height] }
    }

    pub fn aspect(&self, screen: [i32; 2]) -> f32 {
        let [width, height] = self.pixels(screen).size;
        if height == 0.0 { 1.0 } else { width / height }
    }
}

impl<O: Outside> World<O> {
    pub fn hang_a_camera(&mut self, thing: Thing, camera: Camera, is_the_main_one: bool) {
        self.add(thing, PartKind::Camera(camera));
        if is_the_main_one {
            self.main_camera = Some(thing);
        }
    }

    pub fn has_a_camera(&self, thing: Thing) -> bool {
        self.find_part(thing, |kind| matches!(kind, PartKind::Camera(_))).is_some()
    }

    pub fn camera(&self, thing: Thing) -> &Camera {
        let camera = self.parts_of(thing).find_map(|(_, part)| match &part.kind {
            PartKind::Camera(camera) => Some(camera),
            _ => None,
        });
        camera.unwrap_or_else(|| panic!("{} is no camera", self.own(thing).name))
    }

    pub(super) fn camera_mut(&mut self, thing: Thing) -> &mut Camera {
        let found = self.find_part(thing, |kind| matches!(kind, PartKind::Camera(_)));
        let name = &self.things[thing.0 as usize].name;
        match found.map(|part| &mut self.parts[part.0 as usize].kind) {
            Some(PartKind::Camera(camera)) => camera,
            _ => panic!("{name} is no camera"),
        }
    }

    fn main_camera(&self) -> (Thing, &Camera) {
        let thing = self.main_camera.unwrap_or_else(|| panic!("the scene has no main camera"));
        (thing, self.camera(thing))
    }

    pub fn pixels_of_the_main_camera(&self) -> PixelRect {
        self.main_camera().1.pixels(self.screen)
    }

    pub fn camera_from_world(&self, camera: Thing) -> [f32; 16] {
        self.sight_of(camera).camera_from_world
    }

    fn sight(&self) -> Sight {
        self.sight_of(self.main_camera().0)
    }

    fn sight_of(&self, thing: Thing) -> Sight {
        let camera = self.camera(thing);
        let depths = [camera.near, camera.far];
        Sight::of(&self.object(thing).place(), camera.half_height, depths, camera.pixels(self.screen))
    }

    pub(super) fn seen_at(&self, at: Vec3) -> Vec3 {
        let PixelRect { from, size } = self.main_camera().1.pixels(self.screen);
        vec3((at.x - from[0]) / size[0], (at.y - from[1]) / size[1], at.z)
    }

    pub(super) fn shown_at(&self, at: Vec3) -> Vec3 {
        let PixelRect { from, size } = self.main_camera().1.pixels(self.screen);
        let on_the_screen = vec3(size[0] * at.x + from[0], size[1] * at.y + from[1], at.z);
        self.sight().behind_the_screen(on_the_screen)
    }

    pub(super) fn drawn_at(&self, at: Vec3) -> Vec3 {
        self.sight().onto_the_screen(at)
    }

    pub(super) fn ray_through_the_screen(&self, at: Vec3) -> Ray {
        self.eye_of(self.main_camera().0).ray_through(at)
    }

    pub fn eye_of(&self, camera: Thing) -> Eye {
        Eye { sight: self.sight_of(camera), near: self.camera(camera).near }
    }
}

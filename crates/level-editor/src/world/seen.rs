use sf_maps::assets::Placed;
use sf_physics::math::Vec3;
use sf_physics::unity::{Local, Object};

use super::{Outside, World};
use crate::scene::{Scene as _, Thing};

const DRAWN_AS_A_CANVAS: [&str; 2] = ["Canvas", "LoadingCanvas"];

#[derive(Clone, Debug, Default)]
pub struct Seen {
    pub things: Vec<Thing>,
    pub placed: Vec<Placed>,
    pub objects: Vec<Object>,
    pub backgrounds: Vec<(usize, Local)>,
}

#[derive(Clone, Debug)]
pub struct Photograph {
    pub seen: Seen,
    pub eye: Vec3,
    pub half_height: f32,
    pub aspect: f32,
    pub camera_from_world: [f32; 16],
    pub offset_of_the_noise: [f32; 2],
    pub size: [i32; 2],
}

impl Seen {
    pub fn is_shown(&self, node: usize) -> bool {
        std::iter::successors(Some(node), |node| self.placed[*node].parent).all(|node| self.placed[node].is_active)
    }
}

impl<O: Outside> World<O> {
    /// The engine destroys what is doomed after the scripts and before it draws.
    pub fn seen(&self) -> Seen {
        let mut seen = self.seen_in_the_update();
        for (thing, own) in seen.things.iter().zip(&mut seen.placed) {
            own.is_active &= !self.doomed.contains(thing);
        }
        seen
    }

    fn seen_in_the_update(&self) -> Seen {
        let is_drawn = |root: &Thing| {
            self.is_active_in_hierarchy(*root) && !DRAWN_AS_A_CANVAS.contains(&self.own(*root).name.as_str())
        };
        let (things, placed) = self.placed_below_all(self.roots().into_iter().filter(is_drawn));
        let backgrounds = things.iter().copied().enumerate().filter(|(_, own)| self.is_a_script_on(*own, "BackGround"));
        Seen {
            objects: things.iter().map(|thing| self.object(*thing)).collect(),
            backgrounds: backgrounds.map(|(node, thing)| (node, self.local(thing))).collect(),
            things,
            placed,
        }
    }

    pub(super) fn seen_by(&mut self, camera: Thing) -> Photograph {
        Photograph {
            seen: self.seen_in_the_update(),
            eye: self.position(camera),
            half_height: self.camera(camera).half_height,
            aspect: self.aspect_of(camera),
            camera_from_world: self.camera_from_world(camera),
            offset_of_the_noise: [self.random.value(), self.random.value()],
            size: self.screen,
        }
    }
}

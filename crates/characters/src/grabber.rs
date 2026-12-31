use sf_maps::UnityRandom;
use sf_physics::math::Vec3;
use sf_physics::unity::Object;
use sf_physics::{BodyId, Scene};

use crate::grab_handler::{GrabHandler, Holds};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Joint {
    pub connected_body: Option<BodyId>,
    pub anchor: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Collision {
    pub rigidbody: Option<(BodyId, Holds)>,
    pub layer: u8,
    pub point: Vec3,
}

#[derive(Clone, Copy, Debug)]
pub struct Grabber {
    pub joint: Option<Joint>,
    rig: BodyId,
}

impl Grabber {
    pub fn start(rig: BodyId) -> Self {
        Self { joint: None, rig }
    }

    pub fn update(&mut self, is_grabbing: bool) {
        if !is_grabbing {
            self.let_it_go();
        }
    }

    pub fn on_collision_enter(
        handler: &mut GrabHandler,
        index: usize,
        scene: &Scene,
        collision: &Collision,
        random: &mut UnityRandom,
    ) -> Vec<i32> {
        const NOT_TO_HOLD: [u8; 2] = [26, 27];
        const TOO_WEAK: f32 = 0.5;
        let own = handler.grabbers[index];
        let is_too_weak = handler.grab_strength < TOO_WEAK || !handler.is_grabbing;
        if is_too_weak || own.joint.is_some() || NOT_TO_HOLD.contains(&collision.layer) {
            return vec![];
        }
        let struck = collision.rigidbody.map(|(rig, _)| rig);
        let mut held = handler.grabbers.iter().filter_map(|grabber| grabber.joint?.connected_body);
        if held.any(|held| Some(held) != struck) {
            return vec![];
        }
        let clips = match collision.rigidbody {
            Some((_, holds)) => vec![handler.start_grab(holds, random)],
            None => [(); 2].map(|()| handler.start_grab(Holds::SomethingWithAController, random)).into(),
        };
        let hand = Object::alone(&scene.place_of_the_object(own.rig));
        let joint = Joint { connected_body: struck, anchor: hand.inverse_point(collision.point) };
        handler.grabbers[index].joint = Some(joint);
        clips.into_iter().flatten().collect()
    }

    pub fn let_it_go(&mut self) {
        self.joint = None;
    }
}

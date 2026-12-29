use serde::{Deserialize, Serialize};
use sf_maps::Result;
use sf_maps::managed::Record;
use sf_physics::{BodyId, Scene};

use super::FromScript;
use super::drag_handler::DragHandler;
use super::fighter::{Fighter, weigh};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RigidbodySettings {
    pub drag: f32,
    pub max_angular_velocity: f32,
    pub weight_multiplier: f32,
    pub drag_handlers: Vec<DragHandler>,
    pub(crate) fallen: bool,
}

impl FromScript for RigidbodySettings {
    const SCRIPT: &'static str = "RigidbodySettings";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self {
            drag: values.number("drag")?,
            max_angular_velocity: values.number("maxAngularVelocity")?,
            weight_multiplier: values.number("weightMultiplier")?,
            drag_handlers: vec![],
            fallen: false,
        })
    }
}

impl RigidbodySettings {
    /// The engine keeps the inverse of a mass, so even a multiplier of one changes the last digits of some.
    pub(crate) fn start(&mut self, bodies: &[BodyId], scene: &mut Scene) {
        for body in bodies {
            let mass = 1.0 / scene.bodies[*body].inverse_mass * self.weight_multiplier;
            (scene.bodies[*body].mass, scene.bodies[*body].inverse_mass) = (mass, 1.0 / mass);
            weigh(scene, *body);
            let body = &mut scene.bodies[*body];
            if body.drag == 0.0 {
                body.drag = self.drag;
            }
            body.top_spin = self.max_angular_velocity;
            self.drag_handlers.push(DragHandler::of(body));
        }
    }

    pub(crate) fn update(fighter: &mut Fighter) {
        let since_fallen = fighter.info.since_fallen;
        let own = &mut fighter.rigidbody_settings;
        if since_fallen < 0.0 && !own.fallen {
            own.fall();
        }
        if since_fallen > 0.0 && own.fallen {
            own.get_up();
        }
    }

    fn fall(&mut self) {
        self.fallen = true;
        self.drag_handlers.iter_mut().for_each(DragHandler::set_fallen_drag);
    }

    fn get_up(&mut self) {
        self.fallen = false;
        self.drag_handlers.iter_mut().for_each(DragHandler::set_standing_drag);
    }
}

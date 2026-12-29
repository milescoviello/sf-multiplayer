use sf_physics::Push;
use sf_physics::math::{Vec3, vec3};
use sf_physics::script::distance;

use super::Script;
use crate::level::Moment;
use crate::vector;

const DOWN: Vec3 = Vec3 { x: 0.0, y: -1.0, z: 0.0 };
const REACH: f32 = 1.0;
const PASSED_BY_RAYS: u8 = 2;
const NOT_GROUND: u8 = 20;
const SPRING: f32 = 5000.0;
const HOLLOW_FOR_SECONDS: f32 = 0.3;

#[derive(Clone)]
pub struct WeaponPickUp {
    up_force: f32,
    returns_to: Option<Vec3>,
    age: f32,
    is_solid: bool,
}

impl WeaponPickUp {
    pub fn new(up_force: f32, returns_to: Option<[f32; 3]>) -> Self {
        Self { up_force, returns_to: returns_to.map(vector), age: 0.0, is_solid: false }
    }
}

impl Script for WeaponPickUp {
    fn update(&mut self, moment: &mut Moment) {
        let (Some(body), seconds) = (moment.body(), moment.seconds) else { return };
        let from = moment.position(moment.node);
        if let Some(home) = self.returns_to {
            let away = home - moment.local().position;
            moment.stage.scene.bodies[body].shove(away * seconds * SPRING, Push::Acceleration);
        }
        if self.age > HOLLOW_FOR_SECONDS && !self.is_solid {
            self.is_solid = true;
            moment.switch_colliders(true);
        }
        self.age += seconds;
        let scene = &mut moment.stage.scene;
        let below = scene.nearest_on_a_ray(from, DOWN, REACH, |shape| shape.layer != PASSED_BY_RAYS);
        if let Some((_, hit)) = below.filter(|(shape, _)| scene.shapes[*shape].layer != NOT_GROUND) {
            let up = vec3(0.0, seconds * 60.0 * self.up_force / distance(from, hit.point), 0.0);
            scene.bodies[body].shove(up, Push::Acceleration);
        }
    }
}

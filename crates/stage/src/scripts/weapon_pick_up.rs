use sf_physics::Push;
use sf_physics::math::{Vec3, vec3};
use sf_physics::script::distance;

use super::ghost_gun::GhostGun;
use super::{Script, Touch};
use crate::level::Happening;
use crate::moment::Moment;
use crate::vector;

const DOWN: Vec3 = Vec3 { x: 0.0, y: -1.0, z: 0.0 };
const REACH: f32 = 1.0;
const PASSED_BY_RAYS: u8 = 2;
const NOT_GROUND: u8 = 20;
const SPRING: f32 = 5000.0;
const HOLLOW_FOR_SECONDS: f32 = 0.3;

#[derive(Clone)]
pub struct WeaponPickUp {
    pub counter: f32,
    pub cant_be_pickled_up_for: f32,
    pub current_dead_time: f32,
    pub send_the_movement_ability: Option<usize>,
    up_force: f32,
    returns_to: Option<Vec3>,
    is_solid: bool,
    ghost_gun: Option<GhostGun>,
}

impl WeaponPickUp {
    pub fn new(
        up_force: f32,
        cant_be_pickled_up_for: f32,
        returns_to: Option<[f32; 3]>,
        send_the_movement_ability: Option<usize>,
    ) -> Self {
        let returns_to = returns_to.map(vector);
        Self {
            counter: 0.0,
            cant_be_pickled_up_for,
            current_dead_time: 0.0,
            send_the_movement_ability,
            up_force,
            returns_to,
            is_solid: false,
            ghost_gun: None,
        }
    }

    pub fn haunted_by(self, ghost_gun: Option<GhostGun>) -> Self {
        Self { ghost_gun, ..self }
    }

    pub fn un_ending(&self) -> bool {
        self.returns_to.is_some()
    }
}

impl Script for WeaponPickUp {
    fn weapon_pick_up(&mut self) -> Option<&mut WeaponPickUp> {
        Some(self)
    }

    fn on_collision_enter(&mut self, moment: &mut Moment, touch: &Touch) {
        const SHAKE: f32 = 0.1;
        const SOFTENED_BY: f32 = 20.0;
        moment.happened.push(Happening::Shake((-touch.rush * SHAKE).map(|part| part / SOFTENED_BY)));
    }

    fn update(&mut self, moment: &mut Moment) {
        let (Some(body), seconds) = (moment.body(), moment.seconds) else { return };
        let from = moment.position(moment.node);
        if let Some(home) = self.returns_to {
            let away = home - moment.local().position;
            moment.stage.scene.bodies[body].shove(away * seconds * SPRING, Push::Acceleration);
        }
        self.cant_be_pickled_up_for -= seconds;
        let ghost_gun = self.ghost_gun.as_mut();
        if let Some(materials) = ghost_gun.and_then(|own| own.update(self.cant_be_pickled_up_for)) {
            moment.look().materials = materials;
        }
        if self.counter > HOLLOW_FOR_SECONDS && !self.is_solid {
            self.is_solid = true;
            moment.switch_colliders(true);
        }
        self.counter += seconds;
        let scene = &mut moment.stage.scene;
        let below = scene.nearest_on_a_ray(from, DOWN, REACH, |shape| shape.layer != PASSED_BY_RAYS);
        if let Some((_, hit)) = below.filter(|(shape, _)| scene.layer_of_the_object_hit(*shape) != NOT_GROUND) {
            let up = vec3(0.0, seconds * 60.0 * self.up_force / distance(from, hit.point), 0.0);
            scene.bodies[body].shove(up, Push::Acceleration);
        }
    }
}

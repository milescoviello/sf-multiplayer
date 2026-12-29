use sf_physics::Scene;
use sf_physics::math::Vec3;

use super::rig::change_velocity;
use super::{Event, Fighter};
use crate::anatomy::Limb;

impl Fighter {
    pub(crate) fn deal_lava_damage(&mut self, scene: &mut Scene, direction: Vec3, takes_damage: bool) {
        const BURNS_AGAIN_AFTER: f32 = 0.3;
        const DAMAGE: f32 = 35.0;
        const THROWS_BY: f32 = 200.0;
        if self.since_lava < BURNS_AGAIN_AFTER {
            return;
        }
        let force = direction * THROWS_BY;
        change_velocity(scene, self.body(Limb::Hip), force);
        self.events.push(Event::Burned { force });
        self.since_lava = 0.0;
        self.suffer(DAMAGE, takes_damage);
    }

    pub(crate) fn suffer(&mut self, damage: f32, takes_damage: bool) {
        if takes_damage && self.hurt(damage, None) {
            self.events.push(Event::Hurt { damage, kills: self.info.is_dead, by: None });
        }
    }
}

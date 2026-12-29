use sf_maps::Hazard;
use sf_physics::Scene;
use sf_physics::math::Vec3;

use super::rig::{change_velocity, direction};
use super::{Event, Fighter};
use crate::anatomy::Limb;

const LAVA_BURNS_AGAIN_AFTER: f32 = 0.3;
const LAVA_DAMAGE: f32 = 35.0;
const LAVA_THROWS_BY: f32 = 200.0;
const DEADLY: f32 = 500.0;

impl Limb {
    fn is_vital(self) -> bool {
        matches!(self, Self::Head | Self::Torso | Self::LeftLeg | Self::RightLeg)
    }
}

impl Fighter {
    pub(super) fn touch_hazard(
        &mut self,
        scene: &mut Scene,
        hazard: Hazard,
        limb: Limb,
        [normal, at]: [Vec3; 2],
        is_fight_on: bool,
    ) {
        if self.is_moved_elsewhere() {
            return;
        }
        match hazard {
            Hazard::Lava if self.since_lava >= LAVA_BURNS_AGAIN_AFTER => {
                let force = normal * LAVA_THROWS_BY;
                change_velocity(scene, self.body(Limb::Hip), force);
                self.events.push(Event::Burned { force });
                self.since_lava = 0.0;
                self.suffer(LAVA_DAMAGE, is_fight_on);
            }
            Hazard::Kill if limb.is_vital() => {
                self.suffer(DEADLY, is_fight_on);
            }
            Hazard::Edge if self.suffer(DEADLY, is_fight_on) => self.events.push(Event::FellOut { normal, at }),
            _ => {}
        }
    }

    fn suffer(&mut self, damage: f32, is_fight_on: bool) -> bool {
        let is_hurt = is_fight_on && self.hurt(damage, None);
        if is_hurt {
            if self.is_dead {
                self.shakes.push(direction(-self.aim.at()));
            }
            self.events.push(Event::Hurt { damage, kills: self.is_dead, by: None });
        }
        is_hurt
    }
}

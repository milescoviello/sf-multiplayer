use serde::{Deserialize, Serialize};
use sf_maps::managed::Record;
use sf_maps::{Hazard, Result};
use sf_physics::math::Vec3;
use sf_stage::Stage;

use super::FromScript;
use super::anatomy::Limb;
use super::fighter::rig::{UP, angle_degrees, direction};
use super::fighter::{Brawl, Event};
use super::health_handler::{Damage, HealthHandler};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct CheckForGroundCollision {
    pub is_grounded: bool,
    just_switched: bool,
    pub collision_position: Vec3,
}

pub(crate) struct Collision {
    pub limb: Limb,
    pub hazard: Option<Hazard>,
    pub belongs_to_a_controller: bool,
    pub layer: u8,
    pub normal: Vec3,
    pub point: Vec3,
}

impl Limb {
    fn is_vital(self) -> bool {
        matches!(self, Self::Head | Self::Torso | Self::LeftLeg | Self::RightLeg)
    }
}

impl FromScript for CheckForGroundCollision {
    const SCRIPT: &'static str = "CheckForGroundCollision";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self { is_grounded: values.flag("isGrounded")?, ..Self::default() })
    }
}

impl CheckForGroundCollision {
    pub(crate) fn fixed_update(&mut self) {
        self.is_grounded = std::mem::take(&mut self.just_switched);
    }

    fn touch_what_kills(
        brawl: &mut Brawl,
        stage: &mut Stage,
        index: usize,
        hazard: Hazard,
        Collision { limb, normal, point, .. }: &Collision,
    ) {
        const DEADLY: f32 = 500.0;
        let is_the_edge = hazard == Hazard::Edge;
        if brawl.fighters[index].info.is_dead {
            return;
        }
        let was_alive = brawl.fighters[index].health_handler.health > 0.0;
        if limb.is_vital() || is_the_edge {
            HealthHandler::take_damage(brawl, stage, index, Damage::by_nobody(DEADLY));
        }
        let fighter = &mut brawl.fighters[index];
        if was_alive && fighter.health_handler.health <= 0.0 {
            let at = stage.scene.place_of_the_object(fighter.body(*limb)).position;
            fighter.shakes.push(direction(-at));
            if is_the_edge {
                fighter.events.push(Event::FellOut { normal: *normal, at: *point });
                HealthHandler::fall_out(fighter, &mut stage.random);
                fighter.stats.falls += 1;
            }
        }
    }

    pub(crate) fn collide(brawl: &mut Brawl, stage: &mut Stage, index: usize, collision: &Collision) {
        const STEEPEST_GROUND_DEGREES: f32 = 75.0;
        const STEEPEST_WALL_DEGREES: f32 = 95.0;
        const NO_GROUND: [u8; 2] = [26, 27];
        let Collision { limb, hazard, normal, point, .. } = *collision;
        if !stage.side.is_online() || brawl.fighters[index].controller.has_control {
            match hazard {
                Some(Hazard::Lava) => HealthHandler::deal_lava_damage(brawl, stage, index, normal),
                Some(deadly) => Self::touch_what_kills(brawl, stage, index, deadly, collision),
                None => {}
            }
        }
        let fighter = &mut brawl.fighters[index];
        let steep = angle_degrees(UP, normal);
        if collision.belongs_to_a_controller || NO_GROUND.contains(&collision.layer) || steep > STEEPEST_WALL_DEGREES {
            return;
        }
        if steep > STEEPEST_GROUND_DEGREES {
            (fighter.info.since_wall, fighter.info.wall_normal) = (0.0, normal);
        } else {
            fighter.info.ground_checkers[limb as usize] =
                Self { is_grounded: true, just_switched: true, collision_position: point };
        }
    }
}

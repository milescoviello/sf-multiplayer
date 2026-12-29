use serde::{Deserialize, Serialize};
use sf_maps::managed::Record;
use sf_maps::{Hazard, Result};
use sf_physics::Scene;
use sf_physics::math::Vec3;

use super::FromScript;
use super::anatomy::Limb;
use super::fighter::rig::{UP, angle_degrees, direction};
use super::fighter::{Event, Fighter};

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
        fighter: &mut Fighter,
        scene: &Scene,
        hazard: Hazard,
        Collision { limb, normal, point, .. }: &Collision,
        takes_damage: bool,
    ) {
        const DEADLY: f32 = 500.0;
        let is_the_edge = hazard == Hazard::Edge;
        let was_dead = fighter.info.is_dead;
        if !was_dead && (limb.is_vital() || is_the_edge) {
            fighter.suffer(DEADLY, takes_damage);
        }
        if fighter.info.is_dead && !was_dead {
            let at = scene.place_of_the_object(fighter.body(*limb)).position;
            fighter.shakes.push(direction(-at));
            if is_the_edge {
                fighter.events.push(Event::FellOut { normal: *normal, at: *point });
            }
        }
    }

    pub(crate) fn collide(fighter: &mut Fighter, scene: &mut Scene, collision: &Collision, takes_damage: bool) {
        const STEEPEST_GROUND_DEGREES: f32 = 75.0;
        const STEEPEST_WALL_DEGREES: f32 = 95.0;
        const NO_GROUND: [u8; 2] = [26, 27];
        let Collision { limb, hazard, normal, point, .. } = *collision;
        if fighter.controller.has_control {
            match hazard {
                Some(Hazard::Lava) => fighter.deal_lava_damage(scene, normal, takes_damage),
                Some(deadly) => Self::touch_what_kills(fighter, scene, deadly, collision, takes_damage),
                None => {}
            }
        }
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

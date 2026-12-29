use serde::{Deserialize, Serialize};
use sf_maps::Result;
use sf_maps::managed::Record;
use sf_physics::Scene;
use sf_physics::unity::Local;

use super::FromScript;
use super::anatomy::{Anatomy, Limb};
use super::fighter::Fighter;
use super::fighter::rig::{FORWARD, UP, accelerate_spin, position};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Rotation {
    pub looking_right: bool,
    pub rotation_force: f32,
}

impl FromScript for Rotation {
    const SCRIPT: &'static str = "Rotation";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self { looking_right: values.flag("lookingRight")?, rotation_force: values.number("rotationForce")? })
    }
}

impl Rotation {
    pub(crate) fn update(fighter: &Fighter, anatomy: &Anatomy, scene: &mut Scene, seconds: f32) {
        const FAR_AHEAD: f32 = 10.0;
        let hip = fighter.body(Limb::Hip);
        let ahead = if fighter.rotation.looking_right { FORWARD * FAR_AHEAD } else { -(FORWARD * FAR_AHEAD) };
        let object = Local { scale: anatomy.hip_scale, ..scene.local_of_the_object(hip) };
        let across = fighter.holder.holding(object).inverse_point(position(scene, hip) + ahead).x;
        accelerate_spin(scene, hip, UP * seconds * fighter.rotation.rotation_force * -across);
    }
}

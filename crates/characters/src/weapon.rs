use serde::{Deserialize, Serialize};
use sf_maps::managed::Record;
use sf_maps::{Curve, Result};

use super::{FromScript, curve};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Weapon {
    pub is_gun: bool,
    pub shoots_when_swung: bool,
    pub charge: f32,
    pub is_energy_based: bool,
    pub full_auto: bool,
    pub cooldown: f32,
    pub spread: f32,
    pub recoil: f32,
    pub torso_recoil: f32,
    pub shots_before_reload: i64,
    pub reload_time: f32,
    pub shoots_all_bullets: bool,
    pub start_bullets: i64,
    pub movement_multiplier: f32,
    pub position_force: f32,
    pub rotation_force: f32,
    pub swing_force_multiplier: f32,
    pub gradual_rotation_speed: f32,
    pub swing_time: f32,
    pub swing_torque: f32,
    pub inverse_direction_during_windup: bool,
    pub curve: Curve,
    pub seconds_of_use: f32,
    pub shoot_delay: f32,
    pub shoots_where_aimed: bool,
    pub spins_when_thrown: bool,
    pub shake: f32,
    pub lasts_seconds: f32,
    pub is_lost_on_reload: bool,
    pub turns_into: Option<usize>,
    pub rests_seconds_once_lost: f32,
    #[serde(default)]
    pub needed_objects: Vec<usize>,
}

impl FromScript for Weapon {
    const SCRIPT: &'static str = "Weapon";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self {
            is_gun: values.flag("isGun")?,
            shoots_when_swung: values.flag("shootAnyway")?,
            charge: if values.flag("isCharged")? {
                values.number("currentCharge")? / values.number("maxChargeTime")?
            } else {
                1.0
            },
            is_energy_based: values.flag("isEnergyBased")?,
            full_auto: values.flag("fullAuto")?,
            cooldown: values.number("cd")?,
            spread: values.number("spread")?,
            recoil: values.number("recoil")?,
            torso_recoil: values.number("torsoRecoil")?,
            shots_before_reload: values.integer("shotsBeforeReload")?,
            reload_time: values.number("reloadTime")?,
            shoots_all_bullets: values.flag("shootAllBullets")?,
            start_bullets: values.integer("startBullets")?,
            movement_multiplier: values.number("movementMultiplier")?,
            position_force: values.number("positionForce")?,
            rotation_force: values.number("rotationForce")?,
            swing_force_multiplier: values.number("swingForceMultiplier")?,
            gradual_rotation_speed: values.number("gradualRotationSpeed")?,
            swing_time: values.number("swingTime")?,
            swing_torque: values.number("swingTorque")?,
            inverse_direction_during_windup: values.flag("inverseDirectionDuringWindup")?,
            curve: curve(values, "curve")?,
            seconds_of_use: values.number("secondsOfUse")?,
            shoot_delay: values.number("shoodDelay")?,
            shoots_where_aimed: values.flag("fixAim")?,
            spins_when_thrown: values.flag("spinWhenThrown")?,
            shake: values.number("screenShakeAmount")?,
            lasts_seconds: values.number("loseWeaponAfter")?,
            is_lost_on_reload: values.flag("loseWeaponOnReload")?,
            turns_into: usize::try_from(values.integer("switchToWeaponOnDisable")?).ok(),
            rests_seconds_once_lost: values.number("cantShootNextFor")?,
            needed_objects: values.parts("neededObjects")?.into_iter().flatten().collect(),
        })
    }
}

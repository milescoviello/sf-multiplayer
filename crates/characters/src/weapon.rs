use sf_maps::managed::{Record, Value};
use sf_maps::{Curve, Result};

use super::{FromScript, curve};

#[derive(Clone, Debug)]
pub struct Weapon {
    pub is_gun: bool,
    pub shoots_when_swung: bool,
    pub is_charged: bool,
    pub is_energy_based: bool,
    pub full_auto: bool,
    pub cooldown: f32,
    pub spread: f32,
    pub max_charge_time: f32,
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
    pub curve: Curve,
    pub seconds_of_use: f32,
    pub shoot_delay: f32,
    pub shoots_where_aimed: bool,
    pub spins_when_thrown: bool,
    pub shake: f32,
    pub lose_weapon_after: f32,
    pub lose_weapon_current_time: f32,
    pub lose_weapon_on_reload: bool,
    pub phase_name: String,
}

fn optional_number(values: &Record, name: &str) -> f32 {
    values
        .fields
        .iter()
        .find(|(field, _)| &**field == name)
        .and_then(|(_, value)| if let Value::Number(number) = value { Some(*number) } else { None })
        .unwrap_or(0.0)
}

fn optional_flag(values: &Record, name: &str) -> bool {
    values
        .fields
        .iter()
        .find(|(field, _)| &**field == name)
        .and_then(|(_, value)| if let Value::Flag(flag) = value { Some(*flag) } else { None })
        .unwrap_or(false)
}

fn optional_text(values: &Record, name: &str) -> String {
    values
        .fields
        .iter()
        .find(|(field, _)| &**field == name)
        .and_then(|(_, value)| if let Value::Text(text) = value { Some(text.clone()) } else { None })
        .unwrap_or_default()
}

impl FromScript for Weapon {
    const SCRIPT: &'static str = "Weapon";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self {
            is_gun: values.flag("isGun")?,
            shoots_when_swung: values.flag("shootAnyway")?,
            is_charged: values.flag("isCharged")?,
            is_energy_based: values.flag("isEnergyBased")?,
            full_auto: values.flag("fullAuto")?,
            cooldown: values.number("cd")?,
            spread: values.number("spread")?,
            max_charge_time: values.number("maxChargeTime")?,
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
            curve: curve(values, "curve")?,
            seconds_of_use: values.number("secondsOfUse")?,
            shoot_delay: values.number("shoodDelay")?,
            shoots_where_aimed: values.flag("fixAim")?,
            spins_when_thrown: values.flag("spinWhenThrown")?,
            shake: values.number("screenShakeAmount")?,
            lose_weapon_after: optional_number(values, "loseWeaponAfter"),
            lose_weapon_current_time: optional_number(values, "loseWeaponCurrentTime"),
            lose_weapon_on_reload: optional_flag(values, "loseWeaponOnReload"),
            phase_name: optional_text(values, "phaseName"),
        })
    }
}

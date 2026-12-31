use serde::{Deserialize, Serialize};
use sf_maps::managed::Record;
use sf_maps::{Curve, Result, UnityRandom};
use sf_physics::math::{Vec3, vec3};
use sf_physics::script::turn_vector;
use sf_stage::{Coroutines, Frame, Stage, Yield};

use super::anatomy::Anatomy;
use super::armory::{Armament, Leftover};
use super::body_part::BodyPart;
use super::fighter::rig::FORWARD;
use super::fighter::{Event, Fighter, Held};
use super::fighting::Fighting;
use super::{FromScript, WeaponPart, count, curve};
use crate::inside_unit_sphere::inside_unit_sphere;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Weapon {
    pub is_gun: bool,
    pub shoots_when_swung: bool,
    pub charge: f64,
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
    pub is_boss_only: bool,
    pub shake: f32,
    pub lasts_seconds: f32,
    pub is_lost_on_reload: bool,
    pub turns_into: Option<usize>,
    pub rests_seconds_once_lost: f32,
    pub phase_name: Option<String>,
    #[serde(default)]
    pub needed_objects: Vec<usize>,
    pub clips: i32,
    pub draw_sounds: i32,
    pub drop_sound: i32,
    pub can_no_change_pitch: bool,
    pub pitch_fix: f32,
    pub volume_fix: f32,
}

impl FromScript for Weapon {
    const SCRIPT: &'static str = "Weapon";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self {
            is_gun: values.flag("isGun")?,
            shoots_when_swung: values.flag("shootAnyway")?,
            charge: if values.flag("isCharged")? {
                f64::from(values.number("currentCharge")?) / f64::from(values.number("maxChargeTime")?)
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
            is_boss_only: values.flag("isBossOnly")?,
            shake: values.number("screenShakeAmount")?,
            lasts_seconds: values.number("loseWeaponAfter")?,
            is_lost_on_reload: values.flag("loseWeaponOnReload")?,
            turns_into: usize::try_from(values.integer("switchToWeaponOnDisable")?).ok(),
            rests_seconds_once_lost: values.number("cantShootNextFor")?,
            phase_name: values.part("bossTimer")?.map(|_| values.text("phaseName").map(str::to_owned)).transpose()?,
            needed_objects: values.parts("neededObjects")?.into_iter().flatten().collect(),
            clips: count(values, "clips")?,
            draw_sounds: count(values, "drawSounds")?,
            drop_sound: count(values, "dropSound")?,
            can_no_change_pitch: values.flag("canNoChangePitch")?,
            pitch_fix: values.number("pitchFix")?,
            volume_fix: values.number("volumeFix")?,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct NetworkShot {
    pub from: Vec3,
    pub toward: Vec3,
    pub sync_index: Option<u16>,
}

#[derive(Clone, Copy, Debug)]
pub(crate) enum ShotBy {
    Attack,
    Message(NetworkShot),
    Weapon,
}

#[derive(Clone, Debug)]
pub(crate) struct Fired {
    pub weapon: usize,
    pub from: Vec3,
    pub toward: Vec3,
    pub sync_index: Option<u16>,
    pub awakes: Option<UnityRandom>,
}

impl Weapon {
    pub(crate) fn on_enable(
        mut held: Held,
        armament: &Armament,
        counter: f32,
        frame: Frame,
        stage: &mut Stage,
    ) -> Held {
        let turn = stage.next_in_the_order_of_updates();
        let random = &mut stage.random;
        held.body_part.iter_mut().for_each(BodyPart::on_enable);
        if counter > 0.0 {
            WeaponPart::invoke(&mut held.parts, &armament.events.ready_to_shoot_event, frame, random);
        } else if armament.settings.lasts_seconds != 0.0 {
            WeaponPart::invoke(&mut held.parts, &armament.events.swing_event, frame, random);
            (held.can_shoot, held.since_shot) = (false, counter);
        }
        let mut draw_once = |durations: &[f32]| {
            for longest in durations.iter().filter(|_| !held.is_awake) {
                random.between(0.0, *longest);
            }
        };
        draw_once(&armament.durations_of_what_it_needs);
        draw_once(&armament.durations_of_its_parts);
        held.parts.iter_mut().for_each(|part| part.awake(random));
        Held {
            is_awake: true,
            has_just_come_on: true,
            turn,
            seconds_of_use_left: armament.settings.seconds_of_use,
            lose_weapon_current_time: 0.0,
            shoots_after: Coroutines::default(),
            shots_of_the_step: vec![],
            reach: None,
            shots_fired: 0,
            ..held
        }
    }

    pub(crate) fn call_swing_event(fighter: &mut Fighter, anatomy: &Anatomy, stage: &mut Stage, weapon: usize) {
        const BLINKS_BY: f32 = 3.0;
        if fighter.armament(anatomy).is_some_and(|armament| armament.blinks) {
            fighter.blink(&mut stage.scene, fighter.aim.forward * BLINKS_BY);
            fighter.events.push(Event::LeftATrail);
        }
        let frame = fighter.frame;
        if let Some(own) = fighter.own_weapon(weapon) {
            WeaponPart::invoke(&mut own.parts, &anatomy.armory[weapon].events.swing_event, frame, &mut stage.random);
        }
    }

    fn disarm(fighter: &mut Fighter, anatomy: &Anatomy, stage: &mut Stage) {
        let Some(settings) = fighter.armament(anatomy).map(|armament| &armament.settings) else { return };
        if settings.rests_seconds_once_lost != 0.0 {
            fighter.fighting.counter = -settings.rests_seconds_once_lost;
        }
        Fighting::dissarm(fighter, stage);
        if let Some(next) = settings.turns_into {
            Fighting::pick_up_weapon(fighter, anatomy, stage, next, fighter.frame.seconds);
        }
    }

    /// A script goes on to the end of its `Update` when that takes its own object away.
    pub(crate) fn update(fighter: &mut Fighter, anatomy: &Anatomy, stage: &mut Stage, seconds: f32) {
        let Some(held) = &mut fighter.held else { return };
        Leftover::pass(&mut held.leftover, &mut held.tree, &mut held.added, stage, seconds);
        held.bodies.retain(|body| held.added.bodies.contains(&Some(*body)));
        let (weapon, armament) = (held.weapon, &anatomy.armory[held.weapon]);
        let settings = &armament.settings;
        if settings.lasts_seconds != 0.0 && fighter.fighting.counter > 0.0 {
            held.lose_weapon_current_time += seconds;
            if held.lose_weapon_current_time > settings.lasts_seconds {
                Self::disarm(fighter, anatomy, stage);
            }
        }
        if fighter.own_weapon(weapon).is_some_and(|own| own.is_spamming) && fighter.fighting.counter > settings.cooldown
        {
            fighter.fighting.counter = 0.0;
            Self::actually_shoot(fighter, anatomy, stage, weapon, ShotBy::Weapon);
        }
        let frame = fighter.frame;
        if let Some(own) = fighter.own_weapon(weapon) {
            own.since_shot += seconds;
            if own.since_shot > settings.cooldown && !own.can_shoot {
                own.can_shoot = true;
                WeaponPart::invoke(&mut own.parts, &armament.events.ready_to_shoot_event, frame, &mut stage.random);
            }
        }
        if fighter.own_weapon(weapon).is_some_and(|own| own.seconds_of_use_left < 0.0) {
            Fighting::dissarm(fighter, stage);
        }
        let holder = fighter.holder.clone();
        if let Some(own) = fighter.own_weapon(weapon).filter(|own| own.is_active) {
            own.seconds_of_use_left -= seconds;
            let forward = turn_vector(own.object(&holder, armament.node).place().rotation, FORWARD);
            let shake = (forward + inside_unit_sphere(&mut stage.random)) * seconds * settings.shake;
            fighter.shakes.push(shake);
        }
    }

    pub(crate) fn shoot(fighter: &mut Fighter, anatomy: &Anatomy, stage: &mut Stage, by: ShotBy) {
        let Some(held) = &mut fighter.held else { return };
        let (weapon, settings) = (held.weapon, &anatomy.armory[held.weapon].settings);
        if settings.shoots_all_bullets {
            held.is_spamming = true;
        }
        if settings.shoot_delay == 0.0 {
            Self::actually_shoot(fighter, anatomy, stage, weapon, by);
        } else if matches!(by, ShotBy::Weapon) {
            held.shots_of_the_step.push(by);
        } else {
            held.shoots_after.wait(Yield::WaitForSeconds(settings.shoot_delay), by);
        }
    }

    pub(crate) fn begin_a_frame(held: &mut Held, anatomy: &Anatomy, seconds: f32) {
        held.shoots_after.begin_a_frame(seconds);
        for by in std::mem::take(&mut held.shots_of_the_step) {
            let delay = anatomy.armory[held.weapon].settings.shoot_delay;
            held.shoots_after.wait(Yield::WaitForSeconds(delay), by);
        }
    }

    pub(crate) fn shoot_after_delay(fighter: &mut Fighter, anatomy: &Anatomy, stage: &mut Stage) {
        let Some(held) = &mut fighter.held else { return };
        let weapon = held.weapon;
        for by in held.shoots_after.due_after_the_updates() {
            Self::actually_shoot(fighter, anatomy, stage, weapon, by);
        }
    }

    fn actually_shoot(fighter: &mut Fighter, anatomy: &Anatomy, stage: &mut Stage, weapon: usize, by: ShotBy) {
        let armament = &anatomy.armory[weapon];
        let settings = &armament.settings;
        let Some(own) = fighter.own_weapon(weapon) else { return };
        own.since_shot = 0.0;
        if settings.shots_before_reload != 0 {
            own.current_shots += 1;
            if own.current_shots >= settings.shots_before_reload {
                (own.current_shots, own.is_spamming) = (0, false);
                own.since_shot = 0.0 - settings.reload_time;
                fighter.fighting.counter = 0.0 - settings.reload_time;
                if settings.is_lost_on_reload {
                    Self::disarm(fighter, anatomy, stage);
                }
            }
        }
        Self::call_swing_event(fighter, anatomy, stage, weapon);
        let holder = fighter.holder.clone();
        let Some(own) = fighter.own_weapon(weapon) else { return };
        own.can_shoot = false;
        let place = own.object(&holder, armament.node);
        let muzzle = armament.muzzle.iter().rev().fold(place.clone(), |above, own| above.holding(*own));
        let (from, mut toward) = if let ShotBy::Message(told) = by {
            (told.from, told.toward)
        } else {
            let forward = turn_vector(place.place().rotation, FORWARD);
            let mut off = || stage.random.between(-settings.spread, settings.spread);
            (muzzle.place().position, vec3(0.0, forward.y + off(), forward.z + off()))
        };
        if settings.shoots_where_aimed {
            toward = fighter.aim.forward;
        }
        toward.x = 0.0;
        fighter.recoil_of(anatomy, &mut stage.scene, weapon, toward);
        let sync_index = if let ShotBy::Message(told) = by { told.sync_index } else { None };
        let awakes = Some(stage.random.clone());
        stage.random.skip(armament.draws_when_a_shot_awakes);
        fighter.fired.push(Fired { weapon, from, toward, sync_index, awakes });
        fighter.play_a_shot(&mut stage.random, weapon, settings);
        if matches!(by, ShotBy::Attack) {
            fighter.events.push(Event::Shot { weapon, from: vec3(0.0, from.y, from.z), toward });
        }
    }
}

use serde::{Deserialize, Serialize};
use sf_maps::Result;
use sf_maps::managed::Record;
use sf_physics::math::Vec3;
use sf_physics::script::{angle_degrees, cross, turn_vector};
use sf_physics::{BodyId, Scene};
use sf_stage::Stage;

use super::anatomy::{Anatomy, Limb};
use super::block_handler::BlockHandler;
use super::fighter::rig::{FORWARD, RIGHT, UP, accelerate, accelerate_spin, direction};
use super::fighter::{Event, Fighter, Piece, Stance};
use super::punch_force::PunchForce;
use super::{FromScript, curve, records};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MoveTheseAsWell {
    pub body: Option<usize>,
    pub multiplier: f32,
}

impl MoveTheseAsWell {
    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self { body: values.part("rig")?, multiplier: values.number("multiplier")? })
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Fighting {
    pub use_this_rig: Option<usize>,
    pub move_these_as_well: Vec<MoveTheseAsWell>,
    pub punch_force: f32,
    pub up_force_when_winding: f32,
    pub punch_curve: sf_maps::Curve,
    pub punch_time: f32,
    pub full_auto: bool,
    pub extra_hit_cooldown: f32,
    pub movement_multiplier: f32,
    #[serde(skip)]
    pub counter: f32,
    #[serde(skip)]
    pub(crate) since_punch: f32,
    #[serde(skip)]
    pub(crate) punch_cd: f32,
    #[serde(skip)]
    pub(crate) hit_left: bool,
    #[serde(skip)]
    pub(crate) stop_hit: bool,
    #[serde(skip)]
    pub(crate) is_swinging: bool,
    #[serde(skip)]
    pub(crate) winding_up: bool,
    #[serde(skip)]
    pub(crate) is_swinging_at_all: bool,
    #[serde(skip)]
    pub(crate) just_attacked: bool,
    #[serde(skip)]
    pub(crate) attacked_targets: Vec<usize>,
    #[serde(skip)]
    pub(crate) attacked_non_target_rigs: Vec<BodyId>,
    #[serde(skip)]
    pub(crate) aiming_vector: Vec3,
    #[serde(skip)]
    pub(crate) punches: Vec<DoPunch>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Rig {
    Limb(Limb),
    Weapon(usize),
}

#[derive(Clone, Debug)]
pub(crate) struct DoPunch {
    rig: Rig,
    with: Option<usize>,
    multiplier: f32,
    t: f32,
    has_set_punch: bool,
}

impl FromScript for Fighting {
    const SCRIPT: &'static str = "Fighting";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self {
            use_this_rig: values.part("UseThisRig")?,
            move_these_as_well: records(values, "moveTheseAsWell")?
                .into_iter()
                .map(MoveTheseAsWell::from_values)
                .collect::<Result<_>>()?,
            punch_force: values.number("punchForce")?,
            up_force_when_winding: values.number("upForceWhenWinding")?,
            punch_curve: curve(values, "punchCurve")?,
            punch_time: values.number("punchTime")?,
            full_auto: values.flag("fullAuto")?,
            extra_hit_cooldown: values.number("extraHitCD")?,
            movement_multiplier: values.number("movementMultiplier")?,
            aiming_vector: FORWARD,
            ..Self::default()
        })
    }
}

impl Fighting {
    pub(crate) fn is_first_hit(&mut self, target: Option<usize>, thing: BodyId) -> bool {
        match target {
            Some(target) if !self.attacked_targets.contains(&target) => self.attacked_targets.push(target),
            None if !self.attacked_non_target_rigs.contains(&thing) => self.attacked_non_target_rigs.push(thing),
            _ => return false,
        }
        true
    }

    pub(crate) fn clashes_with(&self, attacker: &Self) -> bool {
        const LATEST: f64 = 0.3;
        const AT_ONCE: f32 = 0.05;
        (self.since_punch > attacker.since_punch && f64::from(self.since_punch) < LATEST) || self.since_punch < AT_ONCE
    }

    pub(crate) fn fight_state(&mut self, block_handler: &BlockHandler) -> Stance {
        match (block_handler.is_blocking, std::mem::take(&mut self.just_attacked)) {
            (true, _) => Stance::Blocks,
            (false, true) => Stance::Attacks,
            (false, false) => Stance::Idle,
        }
    }

    pub(crate) fn fixed_update(fighter: &Fighter, scene: &mut Scene) {
        const STILL_GROUNDED: f32 = 0.2;
        let Fighter { held, block_handler, info, .. } = fighter;
        if held.is_none() && block_handler.is_blocking && info.since_grounded < STILL_GROUNDED {
            scene.bodies[fighter.body(Limb::Hip)].velocity *= 0.5;
        }
    }

    pub(crate) fn update(fighter: &mut Fighter, anatomy: &Anatomy, scene: &mut Scene, seconds: f32) {
        const HANDS_FORCE: f32 = 50_000.0;
        const HANDS_BEHIND_THE_AIM: f32 = 0.2;
        const WEAPON_AHEAD_OF_THE_AIM: f32 = 0.05;
        const TURNS_AT_ONCE: f32 = 1000.0;
        if fighter.info.since_fallen < 0.0 {
            return;
        }
        let own = &mut fighter.fighting;
        own.counter += seconds;
        own.since_punch += seconds;
        own.punch_cd += seconds;
        let settings = fighter.held.as_ref().map(|held| &anatomy.armory[held.weapon].settings);
        let turns_at_once = settings.is_some_and(|settings| settings.gradual_rotation_speed > TURNS_AT_ONCE);
        let (at, forward) = (fighter.aim.at(), fighter.aim.forward);
        own.aiming_vector = if turns_at_once { forward } else { fighter.aim.helper };
        if let Some((held, settings)) = fighter.held.as_ref().zip(settings) {
            let body = held.body();
            let place = at + forward * WEAPON_AHEAD_OF_THE_AIM;
            Self::hold_weapon_position(scene, body, place, settings.position_force, seconds);
            Self::hold_weapon_rotation(fighter, anatomy, scene, forward, seconds);
            return;
        }
        let behind = if fighter.grab_handler.is_grabbing { 0.0 } else { HANDS_BEHIND_THE_AIM };
        if fighter.grab_handler.is_grabbing || fighter.block_handler.is_blocking {
            for hand in [Limb::LeftHand, Limb::RightHand] {
                let hand = fighter.body(hand);
                Self::hold_weapon_position(scene, hand, at - forward * behind, HANDS_FORCE, seconds);
            }
        }
    }

    pub(crate) fn attack(fighter: &mut Fighter, anatomy: &Anatomy, stage: &mut Stage) {
        const BETWEEN_PUNCHES: f32 = 0.3;
        const WEAPON_SHARE: f32 = 0.5;
        const TORSO_SHARE: f32 = 0.2;
        if fighter.block_handler.is_blocking {
            return;
        }
        let Some(held) = &fighter.held else {
            if fighter.fighting.counter > BETWEEN_PUNCHES && fighter.fighting.punch_cd > 0.0 {
                fighter.fighting.just_attacked = true;
                Self::punch(fighter);
                let varies = fighter.random_between(0.9, 1.1);
                let own = &mut fighter.fighting;
                (own.counter, own.punch_cd) = (0.0, 0.0 - own.extra_hit_cooldown * varies);
            }
            return;
        };
        let (weapon, settings) = (held.weapon, &anatomy.armory[held.weapon].settings);
        if fighter.fighting.counter <= settings.cooldown {
            return;
        }
        (fighter.fighting.counter, fighter.fighting.just_attacked) = (0.0, true);
        if settings.is_gun {
            fighter.shoot(anatomy, stage);
        } else {
            let (own, torso) = (Rig::Weapon(weapon), Rig::Limb(Limb::Torso));
            Self::start_do_punch(fighter, own, Some(weapon), WEAPON_SHARE * settings.swing_force_multiplier);
            Self::start_do_punch(fighter, torso, Some(weapon), TORSO_SHARE * settings.swing_force_multiplier);
        }
        if fighter.use_up_a_bullet() {
            fighter.throw_the_empty_weapon_away(anatomy, stage);
        }
    }

    fn hold_weapon_rotation(fighter: &Fighter, anatomy: &Anatomy, scene: &mut Scene, aim: Vec3, seconds: f32) {
        let Some(held) = &fighter.held else { return };
        let armament = &anatomy.armory[held.weapon];
        let settings = &armament.settings;
        if settings.swing_torque != 0.0 && fighter.fighting.is_swinging_at_all {
            return;
        }
        let turns_back = settings.inverse_direction_during_windup && fighter.fighting.winding_up;
        let aim = if turns_back { -aim } else { aim };
        let forward = turn_vector(held.object(&fighter.holder, armament.node).place().rotation, FORWARD);
        let turn = cross(forward, aim) * angle_degrees(forward, aim);
        accelerate_spin(scene, held.body(), turn * settings.rotation_force * seconds);
    }

    fn hold_weapon_position(scene: &mut Scene, rig: BodyId, place: Vec3, force: f32, seconds: f32) {
        let own = &scene.bodies[rig];
        let away = place - own.pose().point(own.center_in_body.position);
        accelerate(scene, rig, away * force * seconds);
    }

    pub(crate) fn activate_weapon(fighter: &mut Fighter, active: bool) {
        if let Some(held) = &mut fighter.held {
            held.is_active = active;
            fighter.fighting.just_attacked = active;
        }
    }

    fn punch(fighter: &mut Fighter) {
        const IN_THE_AIR: f32 = 0.3;
        const JUST_JUMPED: f32 = 0.4;
        const PUNCH: f32 = 1.5;
        const KICK: f32 = 3.0;
        let Fighter { fighting, info, .. } = fighter;
        let (limb, multiplier) = if let Some(rig) = fighting.use_this_rig {
            (Limb::ALL[rig], PUNCH)
        } else if info.since_grounded > IN_THE_AIR || info.since_jumped < JUST_JUMPED {
            (Limb::LeftKnee, KICK)
        } else {
            fighting.hit_left = !fighting.hit_left;
            (if fighting.hit_left { Limb::RightHand } else { Limb::LeftHand }, PUNCH)
        };
        Self::start_do_punch(fighter, Rig::Limb(limb), None, multiplier);
    }

    pub(crate) fn start_do_punch(fighter: &mut Fighter, rig: Rig, with: Option<usize>, multiplier: f32) {
        let Fighter { fighting: own, info, .. } = fighter;
        own.is_swinging_at_all = true;
        let punch = DoPunch { rig, with, multiplier, t: 0.0, has_set_punch: false };
        own.go_on_or_stop(punch, info.is_dead);
    }

    fn go_on_or_stop(&mut self, punch: DoPunch, is_dead: bool) {
        if punch.t < 1.0 && !is_dead && !self.stop_hit {
            self.punches.push(punch);
            return;
        }
        (self.stop_hit, self.is_swinging) = (false, false);
        (self.winding_up, self.is_swinging_at_all) = (false, false);
    }

    pub(crate) fn go_on_punching(fighter: &mut Fighter, anatomy: &Anatomy, scene: &mut Scene, seconds: f32) {
        for mut punch in std::mem::take(&mut fighter.fighting.punches) {
            Self::do_punch(fighter, anatomy, scene, &mut punch, seconds);
            let is_dead = fighter.info.is_dead;
            fighter.fighting.go_on_or_stop(punch, is_dead);
        }
    }

    /// Mono divides the step by the time of a punch in 64 bits.
    fn do_punch(fighter: &mut Fighter, anatomy: &Anatomy, scene: &mut Scene, punch: &mut DoPunch, seconds: f32) {
        const SHAKE_PER_FORCE: f32 = 1e-5;
        const SECONDS_PER_SHAKE: f32 = 0.0166;
        const TORSO_SHARE: f32 = 0.03;
        const KEPT_SPEED: f32 = 0.7;
        let settings = punch.with.map(|weapon| &anatomy.armory[weapon].settings);
        let (curve, time_to_punch) = settings
            .map_or((&anatomy.fighting.punch_curve, anatomy.fighting.punch_time), |own| (&own.curve, own.swing_time));
        if !punch.has_set_punch && sf_maps::evaluate(curve, punch.t) > 0.0 {
            punch.has_set_punch = true;
            Self::come_out(fighter, anatomy, scene, punch.rig);
        }
        punch.t = (f64::from(punch.t) + f64::from(seconds) / f64::from(time_to_punch)) as f32;
        let strength = sf_maps::evaluate(curve, punch.t);
        let punch_force = fighter.fighting.punch_force;
        let mut toward = fighter.aim.forward;
        if strength < 0.0 {
            fighter.fighting.winding_up = true;
            toward = direction(toward - UP * fighter.fighting.up_force_when_winding);
        }
        fighter.shakes.push(toward * punch_force * SHAKE_PER_FORCE * SECONDS_PER_SHAKE);
        let rig = fighter.body_of(punch.rig);
        if let Some(rig) = rig {
            accelerate(scene, rig, toward * seconds * punch.multiplier * punch_force * strength);
            if let Some(own) = settings.filter(|own| own.swing_torque != 0.0 && matches!(punch.rig, Rig::Weapon(_))) {
                let right = turn_vector(fighter.aim.rotation(), RIGHT);
                accelerate_spin(scene, rig, right * seconds * own.swing_torque * strength);
            }
        }
        for own in &fighter.fighting.move_these_as_well {
            if let Some(body) = own.body {
                let force = toward * own.multiplier * seconds * punch.multiplier * punch_force * strength;
                accelerate(scene, fighter.bodies[body], force);
            }
        }
        let force = toward * seconds * punch.multiplier * punch_force * TORSO_SHARE * strength;
        accelerate(scene, fighter.body(Limb::Torso), force);
        if let Some(rig) = rig {
            scene.bodies[rig].velocity *= KEPT_SPEED;
        }
    }

    fn come_out(fighter: &mut Fighter, anatomy: &Anatomy, scene: &mut Scene, rig: Rig) {
        fighter.fighting.since_punch = 0.0;
        let piece = match rig {
            Rig::Limb(limb) => Piece::Limb(limb),
            Rig::Weapon(_) => Piece::Weapon,
        };
        fighter.events.push(Event::Swung(piece));
        if let Some(body) = fighter.body_of(rig) {
            PunchForce::set_punch(fighter, body);
        }
        fighter.fighting.is_swinging = true;
        if matches!(rig, Rig::Weapon(_)) {
            fighter.call_swing_event(anatomy, scene);
        }
    }

    pub(crate) fn set_fight_state(fighter: &mut Fighter, anatomy: &Anatomy, state: Stance) {
        match state {
            Stance::Idle | Stance::Attacks => fighter.block_handler.end_block(),
            Stance::Blocks => BlockHandler::start_block(fighter),
        }
        if fighter.armament(anatomy).is_some_and(|armament| armament.settings.is_energy_based) {
            Self::activate_weapon(fighter, state == Stance::Attacks);
        }
    }
}

use std::ops::Range;

use serde::{Deserialize, Serialize};
use sf_maps::Result;
use sf_maps::managed::Record;
use sf_maps::{Drive, Give, Joint, Motion, UnityRandom};
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::script::{angle_degrees, cross, turn_vector};
use sf_physics::unity::{Object, euler_degrees, look_along};
use sf_physics::{BodyId, Scene, Shape};
use sf_stage::{Added, Stage};

use super::anatomy::{Anatomy, Limb};
use super::block_handler::BlockHandler;
use super::fighter::rig::{FORWARD, RIGHT, UP, accelerate, accelerate_spin, direction, length, position};
use super::fighter::{Event, FIRST_LAYER, Fighter, FightingState, Held, Piece};
use super::loose::{Emptied, KEPT_LAYERS, Toss, lay};
use super::network::PackageFire;
use super::punch_force::PunchForce;
use super::{Clips, FromScript, Weapon, WeaponPart, count, curve, records};
use crate::weapon::ShotBy;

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
    pub swings: i32,
    pub throws: i32,
    #[serde(skip)]
    pub counter: f32,
    #[serde(skip)]
    pub since_punch: f32,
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
    #[serde(skip)]
    pub(crate) grabs: Vec<GrabWeapon>,
    #[serde(skip)]
    pub has_requested_throw: bool,
    #[serde(skip)]
    pub(crate) package_fires: Vec<PackageFire>,
}

/// Every weapon that is taken starts one of its own, and all of them reach for the weapon that is held by then.
#[derive(Clone, Copy, Debug)]
pub(crate) struct GrabWeapon {
    began: u64,
    pub(crate) waits_for_the_next_frame: bool,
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
    pub(crate) turn: Option<u64>,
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
            swings: count(values, "swings")?,
            throws: count(values, "throws")?,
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

    pub(crate) fn fight_state(&mut self, block_handler: &BlockHandler) -> FightingState {
        match (block_handler.is_blocking, std::mem::take(&mut self.just_attacked)) {
            (true, _) => FightingState::Blocking,
            (false, true) => FightingState::Attacking,
            (false, false) => FightingState::Idle,
        }
    }

    pub(crate) fn fixed_update(fighter: &Fighter, scene: &mut Scene) {
        const STILL_GROUNDED: f32 = 0.2;
        let Fighter { held, block_handler, info, .. } = fighter;
        if held.is_none() && block_handler.is_blocking && info.since_grounded < STILL_GROUNDED {
            scene.slow_down(fighter.body(Limb::Hip), 0.5);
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
                let varies = stage.random.between(0.9, 1.1);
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
            Weapon::shoot(fighter, anatomy, stage, ShotBy::Attack);
            fighter.stats.bullets_shot += 1;
        } else {
            fighter.play_a_shot(&mut stage.random, weapon, settings);
            let (own, torso) = (Rig::Weapon(weapon), Rig::Limb(Limb::Torso));
            Self::start_do_punch(fighter, own, Some(weapon), WEAPON_SHARE * settings.swing_force_multiplier);
            Self::start_do_punch(fighter, torso, Some(weapon), TORSO_SHARE * settings.swing_force_multiplier);
        }
        let is_empty = fighter.held.as_mut().is_some_and(|held| {
            held.bullets_left -= 1;
            held.bullets_left <= 0
        });
        if is_empty {
            Self::throw_the_empty_weapon_away(fighter, anatomy, stage);
        }
    }

    pub(crate) fn drop_weapon(fighter: &mut Fighter, anatomy: &Anatomy, stage: &mut Stage) {
        fighter.is_disarmed = false;
        if let Some((weapon, at)) = Self::place_of_a_drop(fighter).filter(|_| fighter.controller.has_control) {
            fighter.events.push(Event::Dropped { weapon, at });
            if !stage.side.is_online() {
                Self::let_the_weapon_fall(fighter, anatomy, stage, (weapon, at));
            }
        }
        Self::dissarm(fighter, stage);
    }

    pub(crate) fn drop_weapon_without_the_network(fighter: &mut Fighter, anatomy: &Anatomy, stage: &mut Stage) {
        if let Some(dropped) = Self::place_of_a_drop(fighter) {
            Self::let_the_weapon_fall(fighter, anatomy, stage, dropped);
        }
        Self::dissarm(fighter, stage);
    }

    fn place_of_a_drop(fighter: &Fighter) -> Option<(usize, Vec3)> {
        const BEHIND_THE_AIM: f32 = 0.3;
        let at = fighter.aim.at() - fighter.aim.forward * BEHIND_THE_AIM;
        fighter.held.as_ref().map(|held| (held.weapon, vec3(0.0, at.y, at.z)))
    }

    fn let_the_weapon_fall(fighter: &mut Fighter, anatomy: &Anatomy, stage: &mut Stage, (weapon, at): (usize, Vec3)) {
        const LEAPS: f32 = 10.0;
        let toss = Toss::Drops { layer: Some(fighter.layer), leaps: LEAPS, spins: true };
        let place = Transform { position: at, rotation: Quat::IDENTITY };
        fighter.tossed = lay(anatomy, stage, weapon, &place, (toss, 0.0));
    }

    pub(crate) fn throw_weapon(fighter: &mut Fighter, anatomy: &Anatomy, stage: &mut Stage, seconds: f32) {
        const BEHIND_THE_AIM: f32 = 0.5;
        let Some(held) = &fighter.held else { return };
        let (weapon, toward, aim) = (held.weapon, fighter.aim.forward, fighter.fighting.aiming_vector);
        let at = fighter.aim.at() - toward * BEHIND_THE_AIM;
        let at = vec3(0.0, at.y, at.z);
        if stage.side.is_online() && fighter.controller.has_control {
            if !std::mem::replace(&mut fighter.fighting.has_requested_throw, true) {
                fighter.events.push(Event::Threw { weapon, at, toward, aim });
            }
            return;
        }
        fighter.events.push(Event::Threw { weapon, at, toward, aim });
        fighter.play_one_shot(&mut stage.random, Clips::Throws, fighter.fighting.throws, 1.0);
        let spins = anatomy.armory[weapon].settings.spins_when_thrown;
        let toss = Toss::Flies { by: usize::from(fighter.own_layer - FIRST_LAYER), layer: fighter.layer, aim, spins };
        fighter.toss(
            anatomy,
            stage,
            weapon,
            &Transform { position: at, rotation: look_along(toward) },
            (toss, seconds),
        );
        Self::follow_through_a_throw(fighter, stage);
    }

    fn throw_the_empty_weapon_away(fighter: &mut Fighter, anatomy: &Anatomy, stage: &mut Stage) {
        const BEHIND_THE_AIM: f32 = 0.3;
        let Some(held) = &fighter.held else { return };
        let at = fighter.aim.at() - fighter.aim.forward * BEHIND_THE_AIM;
        let turn = euler_degrees(held.object(&fighter.holder, anatomy.armory[held.weapon].node).place().rotation);
        let (weapon, at, degrees) = (held.weapon, vec3(0.0, at.y, at.z), [turn.y, turn.z]);
        fighter.events.push(Event::ThrewAway { weapon, at, degrees });
        let own = (weapon, &held.tree, held.leftover);
        let emptied = Emptied::new(&anatomy.armory[weapon], own, at, degrees);
        fighter.emptied = Some(emptied).zip(Self::put_the_weapon_away(fighter, stage));
    }

    pub fn follow_through_a_throw(fighter: &mut Fighter, stage: &mut Stage) {
        const SHAKE: f32 = 0.3;
        Self::dissarm(fighter, stage);
        Self::start_do_punch(fighter, Rig::Limb(Limb::RightHand), None, 1.0);
        fighter.fighting.counter = 0.0;
        fighter.shakes.push(fighter.aim.forward * SHAKE);
    }

    pub fn dissarm(fighter: &mut Fighter, stage: &mut Stage) {
        if let Some(put_away) = Self::put_the_weapon_away(fighter, stage) {
            Self::switch_off(fighter, stage, put_away);
        }
    }

    pub(crate) fn switch_off(fighter: &mut Fighter, stage: &mut Stage, (weapon, added): (usize, Added)) {
        let Some(held) = fighter.put_away.get_mut(&weapon) else { return };
        stage.switch_off(&held.tree, &added);
        held.saw.iter_mut().for_each(|saw| saw.switch_off(stage, &fighter.holder));
    }

    fn put_the_weapon_away(fighter: &mut Fighter, stage: &mut Stage) -> Option<(usize, Added)> {
        fighter.fighting.has_requested_throw = false;
        let mut held = fighter.held.take()?;
        let weapon = held.weapon;
        let bodies = held.added.bodies.iter();
        held.before = bodies.map(|body| body.map(|body| stage.scene.bodies[body])).collect();
        held.bodies.clear();
        let added = std::mem::take(&mut held.added);
        held.parts.iter_mut().for_each(WeaponPart::on_disable);
        fighter.movement_ability.boss_timer.connect_weapon(None);
        let clips = Clips::Drops { weapon };
        fighter.play_one_shot(&mut stage.random, clips, held.drop_sound, 1.0);
        fighter.put_away.insert(weapon, held);
        Some((weapon, added))
    }

    /// Unity runs a coroutine up to its first pause at once, and goes on with it only in the next frame.
    pub(crate) fn pick_up_weapon(
        fighter: &mut Fighter,
        anatomy: &Anatomy,
        stage: &mut Stage,
        weapon: usize,
        seconds: f32,
    ) {
        if fighter.held.is_some() {
            Self::drop_weapon(fighter, anatomy, stage);
        }
        Self::set_weapon(fighter, anatomy, stage, weapon);
        if Self::grab_weapon(fighter, anatomy, stage, seconds) {
            let began = stage.next_in_the_order_of_updates();
            fighter.fighting.grabs.push(GrabWeapon { began, waits_for_the_next_frame: true });
        }
    }

    fn set_weapon(fighter: &mut Fighter, anatomy: &Anatomy, stage: &mut Stage, weapon: usize) {
        let armament = &anatomy.armory[weapon];
        let place = fighter.holder.pose();
        let (kept, added) = if let Some(kept) = fighter.put_away.remove(&weapon) {
            let added = stage.switch_on_again(&kept.tree, place, &kept.before);
            (kept, added)
        } else {
            let mut held = Held::new(weapon, armament, &fighter.holder);
            held.hold_still(fighter.is_held_still);
            let added = stage.switch_on(&held.tree, place);
            (held, added)
        };
        let bodies: Vec<BodyId> = added.bodies[armament.node..].iter().copied().flatten().collect();
        let is_own = |shape: &&mut Shape| shape.body.is_some_and(|body| bodies.contains(&body));
        for shape in stage.scene.shapes.iter_mut().filter(is_own) {
            if !KEPT_LAYERS.contains(&shape.layer) {
                shape.layer = fighter.layer;
            }
        }
        for body in added.bodies_with_an_own_collider() {
            let layer = &mut stage.scene.bodies[body].layer;
            if !KEPT_LAYERS.contains(layer) {
                *layer = fighter.layer;
            }
        }
        let mut held = Held { bodies, added, bullets_left: armament.settings.start_bullets, ..kept };
        held.saw.iter_mut().for_each(|saw| saw.switch_on(stage, &fighter.holder, fighter.layer));
        fighter.play_one_shot(&mut stage.random, Clips::Draws { weapon }, armament.settings.draw_sounds, 1.0);
        fighter.held = Some(Weapon::on_enable(held, armament, fighter.fighting.counter, fighter.frame, stage));
        if armament.settings.phase_name.is_some() {
            fighter.movement_ability.boss_timer.connect_weapon(Some(&armament.settings));
            fighter.events.push(Event::PhaseBegan);
        }
    }

    fn grab_weapon(fighter: &mut Fighter, anatomy: &Anatomy, stage: &mut Stage, seconds: f32) -> bool {
        const WITHIN_REACH: f32 = 0.3;
        const HAND_FORCE: f32 = 50_000.0;
        let Some(held) = &fighter.held else { return false };
        let (hand, weapon, kind) = (fighter.body(Limb::RightHand), held.body(), held.weapon);
        if length(position(&stage.scene, hand) - position(&stage.scene, weapon)) > WITHIN_REACH {
            let rotation = fighter.aim.rotation();
            fighter.put_the_weapon(anatomy, stage, &Transform { position: fighter.aim.at(), rotation });
            let from = stage.scene.place_of_the_object(hand).position;
            let toward = position(&stage.scene, weapon) - from;
            accelerate(&mut stage.scene, hand, toward * HAND_FORCE * seconds);
            return true;
        }
        let weapon_place = held.object(&fighter.holder, anatomy.armory[kind].node);
        let grip = weapon_place.place_of_a_child(held.grip);
        let own = &anatomy.tree.nodes[anatomy.nodes[Limb::RightHand as usize]];
        let hand_place = fighter.put(stage, (hand, own), &grip, anatomy.hand_scale);
        Self::attach_hand(stage, (hand, &hand_place), (weapon, &weapon_place));
        false
    }

    pub(crate) fn go_on_grabbing(
        fighter: &mut Fighter,
        anatomy: &Anatomy,
        stage: &mut Stage,
        seconds: f32,
        began: &Range<u64>,
    ) {
        let mut grabs = std::mem::take(&mut fighter.fighting.grabs);
        let (waiting, hand) = (grabs.len(), fighter.body(Limb::RightHand));
        let before = (waiting > 0).then(|| stage.scene.place_of_the_object(hand));
        grabs.retain_mut(|grab| {
            !began.contains(&grab.began)
                || std::mem::take(&mut grab.waits_for_the_next_frame)
                || Self::grab_weapon(fighter, anatomy, stage, seconds)
        });
        if grabs.len() < waiting {
            fighter.hand_before_the_grab = before;
        }
        fighter.fighting.grabs = grabs;
    }

    fn attach_hand(stage: &mut Stage, hand: (BodyId, &Object), weapon: (BodyId, &Object)) {
        const GIVES_WAY_BY_DEGREES: f32 = 30.0;
        const PROJECTED_FROM: f32 = 0.1;
        let still = Drive { spring: 0.0, damper: 0.0, max_force: f32::MAX };
        let joint = Joint {
            file_order: 0,
            connected: None,
            anchor: hand.1.inverse_point(weapon.1.place().position).to_array(),
            connected_anchor: [0.0; 3],
            finds_connected_anchor: true,
            axis: [1.0, 0.0, 0.0],
            secondary_axis: [0.0, 1.0, 0.0],
            linear: [Motion::Locked; 3],
            angular: [Motion::Limited; 3],
            linear_limit: 0.0,
            twist_limits: [-GIVES_WAY_BY_DEGREES, GIVES_WAY_BY_DEGREES],
            swing_limits: [GIVES_WAY_BY_DEGREES; 2],
            linear_give: Give::default(),
            twist_give: Give::default(),
            swing_give: Give::default(),
            linear_drives: [still; 3],
            twist_drive: still,
            swing_drive: still,
            target_position: [0.0; 3],
            collide_connected: false,
            projection_distance: Some(PROJECTED_FROM),
            break_force: None,
        };
        stage.tie(hand, Some(weapon), &joint);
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
        let punch = DoPunch { rig, with, multiplier, t: 0.0, has_set_punch: false, turn: None };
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

    pub(crate) fn go_on_with_the_first_punch(
        fighter: &mut Fighter,
        anatomy: &Anatomy,
        stage: &mut Stage,
        seconds: f32,
    ) {
        let mut punch = DoPunch { turn: None, ..fighter.fighting.punches.remove(0) };
        Self::do_punch(fighter, anatomy, stage, &mut punch, seconds);
        let is_dead = fighter.info.is_dead;
        fighter.fighting.go_on_or_stop(punch, is_dead);
    }

    /// Mono divides the step by the time of a punch in 64 bits.
    fn do_punch(fighter: &mut Fighter, anatomy: &Anatomy, stage: &mut Stage, punch: &mut DoPunch, seconds: f32) {
        const SHAKE_PER_FORCE: f32 = 1e-5;
        const SECONDS_PER_SHAKE: f32 = 0.0166;
        const TORSO_SHARE: f32 = 0.03;
        const KEPT_SPEED: f32 = 0.7;
        let settings = punch.with.map(|weapon| &anatomy.armory[weapon].settings);
        let (curve, time_to_punch) = settings
            .map_or((&anatomy.fighting.punch_curve, anatomy.fighting.punch_time), |own| (&own.curve, own.swing_time));
        if !punch.has_set_punch && sf_maps::evaluate(curve, punch.t) > 0.0 {
            punch.has_set_punch = true;
            Self::come_out(fighter, anatomy, stage, punch.rig);
        }
        let scene = &mut stage.scene;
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
            scene.slow_down(rig, KEPT_SPEED);
        }
    }

    fn come_out(fighter: &mut Fighter, anatomy: &Anatomy, stage: &mut Stage, rig: Rig) {
        fighter.play_one_shot(&mut stage.random, Clips::Swings, fighter.fighting.swings, 0.5);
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
        if let Rig::Weapon(weapon) = rig {
            Weapon::call_swing_event(fighter, anatomy, stage, weapon);
            if anatomy.armory[weapon].settings.shoots_when_swung {
                Weapon::shoot(fighter, anatomy, stage, ShotBy::Weapon);
            }
        }
    }

    pub(crate) fn set_fight_state(
        fighter: &mut Fighter,
        anatomy: &Anatomy,
        random: &mut UnityRandom,
        state: FightingState,
    ) {
        match state {
            FightingState::Idle | FightingState::Attacking => fighter.block_handler.end_block(),
            FightingState::Blocking => BlockHandler::start_block(fighter, random),
        }
        if fighter.armament(anatomy).is_some_and(|armament| armament.settings.is_energy_based) {
            Self::activate_weapon(fighter, state == FightingState::Attacking);
        }
    }
}

use serde::{Deserialize, Serialize};
use sf_maps::managed::Record;
use sf_maps::{Result, UnityRandom};
use sf_physics::math::Vec3;
use sf_physics::{BodyId, Scene};
use sf_stage::Stage;

use super::anatomy::Limb;
use super::block_handler::BlockHandler;
use super::body_part::{BodyPart, Owner, Wound};
use super::fighter::brawl::knock;
use super::fighter::{Brawl, Event, Fighter, Piece};
use super::{Clips, FromScript, count};
use crate::inside_unit_sphere::inside_unit_sphere;
use crate::steam_stats_and_achievements::EAchievement;

const FORCE: f32 = 15.0;
const BETWEEN_HITS: f32 = 0.2;
const COUNTER_AFTER_A_HIT: f32 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PunchForce {
    pub damage_multiplier: f32,
    pub force_multiplier: f32,
    pub unblockable: bool,
    pub only_me: bool,
    pub stop_hit_on_ground_collision: bool,
    pub(crate) me_counter: f32,
    pub(crate) effect_cd: f32,
    pub(crate) has_hit_ground_yet: bool,
    pub clips: i32,
    pub clips_block: i32,
}

impl Default for PunchForce {
    fn default() -> Self {
        Self {
            damage_multiplier: 1.0,
            force_multiplier: 1.0,
            unblockable: false,
            only_me: false,
            stop_hit_on_ground_collision: false,
            me_counter: 0.0,
            effect_cd: 0.0,
            has_hit_ground_yet: false,
            clips: 0,
            clips_block: 0,
        }
    }
}

pub(crate) struct Collision {
    pub own: (usize, Piece),
    pub own_body: BodyId,
    pub other: Option<BodyId>,
    pub other_layer: u8,
    pub relative_velocity: f32,
    pub at: Vec3,
}

impl FromScript for PunchForce {
    const SCRIPT: &'static str = "PunchForce";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self {
            damage_multiplier: values.number("damageMultiplier")?,
            force_multiplier: values.number("forceMultiplier")?,
            unblockable: values.flag("unblockable")?,
            only_me: values.flag("onlyMe")?,
            stop_hit_on_ground_collision: values.flag("stopHitOnGroundCollision")?,
            clips: count(values, "clips")?,
            clips_block: count(values, "clipsBlock")?,
            ..Self::default()
        })
    }
}

fn slow_down(scene: &mut Scene, body: BodyId) {
    const LIGHT: f32 = 300.0;
    const KEPT_BY_LIGHT_THINGS: f32 = 0.3;
    if scene.bodies[body].told_mass() < LIGHT {
        scene.slow_down(body, KEPT_BY_LIGHT_THINGS);
    }
}

impl PunchForce {
    pub(crate) fn update(&mut self, seconds: f32) {
        self.me_counter += seconds;
        self.effect_cd += seconds;
    }

    pub(crate) fn set_punch(fighter: &mut Fighter, scene: &Scene, body: BodyId) {
        let Some(own) = fighter.punch_force_of(body) else { return };
        (own.me_counter, own.has_hit_ground_yet) = (0.0, false);
        fighter.fighting.attacked_targets.clear();
        fighter.fighting.attacked_non_target_rigs.clear();
        let at = scene.place_of_the_object(body).position;
        fighter.events.push(Event::Swung { at, toward: fighter.aim.forward });
    }

    pub(crate) fn on_collision_enter(brawl: &mut Brawl, stage: &mut Stage, collision: &Collision) {
        const LEAST_SPEED: f32 = 5.0;
        const HITS_FOR: f32 = 0.2;
        const LONG_PUNCH: f32 = 1.0;
        let Collision { own: (index, _), own_body, other, .. } = *collision;
        let punch_time = brawl.anatomy.fighting.punch_time;
        let me = &mut brawl.fighters[index];
        let Some(own) = me.punch_force_of(own_body).copied() else { return };
        let is_late = me.fighting.since_punch > HITS_FOR && punch_time < LONG_PUNCH;
        let is_over = punch_time > LONG_PUNCH && !me.fighting.is_swinging;
        if collision.relative_velocity < LEAST_SPEED || is_late || is_over {
            return;
        }
        let Some(hit) = other else { return Self::hit_the_ground(me, collision) };
        if me.info.is_dead || (own.only_me && own.me_counter > punch_time) {
            return;
        }
        let struck = brawl.owners.get(&hit).copied();
        if struck.is_none() && brawl.snake_with(hit).is_some() {
            return own.hit_a_snake(brawl, stage, collision, hit);
        }
        if !brawl.fighters[index].fighting.is_first_hit(struck.map(|(target, _)| target), hit) {
            return;
        }
        match struck {
            Some(struck) => own.hit_a_player(brawl, stage, collision, hit, struck),
            None => own.push_a_thing(brawl, stage, index, hit),
        }
    }

    pub(crate) fn play_punch_sound(fighter: &mut Fighter, random: &mut UnityRandom) {
        const SHAKES: f32 = 0.02;
        let Some(clips) = fighter.first_punch_force().map(|own| own.clips) else { return };
        fighter.play_one_shot(random, Clips::Punches { weapon: None }, clips, 1.0);
        fighter.shakes.push(fighter.aim.forward * FORCE * SHAKES);
    }

    fn hit_the_ground(fighter: &mut Fighter, collision: &Collision) {
        const NO_GROUND: [u8; 2] = [26, 27];
        let Some(own) = fighter.punch_force_of(collision.own_body) else { return };
        if own.has_hit_ground_yet || NO_GROUND.contains(&collision.other_layer) {
            return;
        }
        own.has_hit_ground_yet = true;
        if own.stop_hit_on_ground_collision {
            fighter.fighting.stop_hit = true;
        }
    }

    /// Online the game looks for what it has to tell on the root of the map, finds nothing there and pushes nothing.
    fn push_a_thing(self, brawl: &Brawl, stage: &mut Stage, index: usize, hit: BodyId) {
        let me = &brawl.fighters[index];
        slow_down(&mut stage.scene, hit);
        if me.controller.has_control && !stage.side.is_online() {
            knock(&mut stage.scene, hit, me.aim.forward * (FORCE * self.force_multiplier) * 100.0);
        }
    }

    fn hit_a_player(
        self,
        brawl: &mut Brawl,
        stage: &mut Stage,
        collision: &Collision,
        hit: BodyId,
        (target, struck): (usize, Piece),
    ) {
        const PARRY_FOR: f32 = 0.3;
        const PARRIED_FOR: f32 = 1.5;
        const GUARDED: f32 = 0.5;
        let Collision { own: (index, piece), own_body, at, .. } = *collision;
        let part = brawl.body_part(hit).map(|(_, part)| *part);
        let Ok([me, other]) = brawl.fighters.get_disjoint_mut([index, target]) else { return };
        let (toward, acts) = (me.aim.forward, me.controller.has_control);
        let blocks = other.block_handler;
        let is_guarded = blocks.is_blocking && !self.unblockable && blocks.guards_against(toward);
        let force = if is_guarded { FORCE * GUARDED } else { FORCE };
        let mut pushes = Vec::new();
        if self.unblockable || !blocks.is_blocking && blocks.since_block_start > PARRY_FOR {
            slow_down(&mut stage.scene, hit);
            pushes.push((target, struck, toward * (force * self.force_multiplier) * 100.0));
        }
        let effect_cd = me.punch_force_of(own_body).map_or(0.0, |own| own.effect_cd);
        if effect_cd > BETWEEN_HITS {
            me.shakes.push(toward * force * 0.01);
            if is_guarded && blocks.since_block_start < PARRY_FOR {
                me.fighting.counter = -PARRIED_FOR;
                if acts {
                    let force = -toward * force * 1000.0;
                    knock(&mut stage.scene, me.body(Limb::Torso), force);
                    me.events.push(Event::Blocked { target, force });
                    other.stats.blocks += 1;
                    BlockHandler::do_block(brawl, &mut stage.random, target);
                }
            } else if !self.unblockable && other.fighting.clashes_with(&me.fighting) {
                let clips = Clips::Parries { weapon: me.weapon_of(piece) };
                let length = me.punch_force_of(own_body).map_or(0, |own| own.clips_block);
                me.play_one_shot(&mut stage.random, clips, length, 1.0);
                let mut spark = || at + inside_unit_sphere(&mut stage.random) * 0.3;
                let sparks = (0..brawl.anatomy.parry_particles).map(|_| spark()).collect();
                me.events.push(Event::Clashed { target, sparks });
                knock(&mut stage.scene, me.body(Limb::Torso), toward * (force * -self.force_multiplier) * 200.0);
            } else if let Some(own) = me.punch_force_of(own_body) {
                own.effect_cd = 0.0;
                let length = own.clips;
                let Some(part) = part else { return brawl.push_all(stage, index, pushes) };
                let torso = Piece::Limb(Limb::Torso);
                me.fighting.counter = COUNTER_AFTER_A_HIT;
                me.stats.punches_landed += 1;
                if acts {
                    let clips = Clips::Punches { weapon: me.weapon_of(piece) };
                    me.play_one_shot(&mut stage.random, clips, length, 1.0);
                    me.shakes.push(toward * force * 0.02);
                }
                (me.info.since_grounded, me.standing.gravity, other.standing.gravity) = (0.0, 0.0, 0.0);
                pushes.push((target, torso, toward * (force * self.force_multiplier * part.weakness) * 200.0));
                pushes.push((index, torso, toward * force * 100.0));
                let damage = force * 1.5 * self.damage_multiplier;
                let wound = Wound { damage, position: at, direction: toward, damager: Some(index) };
                Self::strike(brawl, stage, hit, piece, wound);
            }
        }
        brawl.push_all(stage, index, pushes);
    }

    fn strike(brawl: &mut Brawl, stage: &mut Stage, hit: BodyId, piece: Piece, wound: Wound) {
        let Some((owner, _)) = brawl.body_part(hit) else { return };
        let (damager, was_alive) = (wound.damager, brawl.is_alive(owner));
        BodyPart::take_physical_damage_with_particle(brawl, stage, hit, wound);
        if was_alive && !brawl.is_alive(owner) {
            let is_in_the_air = damager.is_some_and(|damager| !brawl.fighters[damager].info.is_grounded);
            let is_a_kick = match piece {
                Piece::Limb(limb) if limb.is_a_knee() => is_in_the_air && !matches!(owner, Owner::Snake(_)),
                Piece::Limb(limb) => matches!(limb, Limb::LeftLeg | Limb::RightLeg),
                Piece::Weapon => false,
            };
            if is_a_kick {
                brawl.steam_stats.unlock_achievement(EAchievement::YourKungFuIsStrong);
            }
        }
    }

    fn hit_a_snake(self, brawl: &mut Brawl, stage: &mut Stage, collision: &Collision, hit: BodyId) {
        let index = collision.own.0;
        let Some((owner, part)) = brawl.body_part(hit) else { return };
        let weakness = part.weakness;
        let Some(torso) = brawl.torso_of(owner) else { return };
        let me = &mut brawl.fighters[index];
        if !me.fighting.is_first_hit(None, torso) {
            return;
        }
        let (toward, acts) = (me.aim.forward, me.controller.has_control);
        slow_down(&mut stage.scene, hit);
        if acts && !stage.side.is_online() {
            knock(&mut stage.scene, hit, toward * (FORCE * self.force_multiplier) * 100.0);
        }
        let Some(own) = me.punch_force_of(collision.own_body).filter(|own| own.effect_cd > BETWEEN_HITS) else {
            return;
        };
        own.effect_cd = 0.0;
        me.fighting.counter = COUNTER_AFTER_A_HIT;
        me.stats.punches_landed += 1;
        (me.info.since_grounded, me.standing.gravity) = (0.0, 0.0);
        me.shakes.push(toward * FORCE * 0.01);
        if acts {
            me.shakes.push(toward * FORCE * 0.02);
            let damage = FORCE * 1.5 * self.damage_multiplier;
            let wound = Wound { damage, position: collision.at, direction: toward, damager: Some(index) };
            Self::strike(brawl, stage, hit, collision.own.1, wound);
            knock(&mut stage.scene, torso, toward * (FORCE * self.force_multiplier * weakness) * 200.0);
            brawl.push(stage, index, (index, Piece::Limb(Limb::Torso)), toward * FORCE * 100.0);
        }
    }
}

#[cfg(test)]
mod tests {
    use sf_maps::{PhysicsSettings, UnityRandom};
    use sf_physics::math::{Vec3, vec3};
    use sf_physics::script::turn_vector;
    use sf_physics::unity::{from_euler_degrees, stored_rotation};
    use sf_stage::Stage;

    use crate::answers::compare;
    use crate::fighter::Event;
    use crate::puppet::puppet;
    use crate::{Brawl, Limb, Moment};

    #[test]
    fn a_punch_that_another_player_tells_of_is_heard_as_in_the_game() {
        let words = |value: Vec3| value.to_array().map(|part| format!("{:08x}", (part + 0.0).to_bits())).join(",");
        compare("PunchForce.PlayPunchSound", |dice, told| {
            let mut stage = Stage::new(&PhysicsSettings::default());
            let mut brawl = Brawl::new(puppet());
            brawl.join(&mut stage, Vec3::ZERO);
            stage.random = UnityRandom::new(dice.roll(1_000_000) as i32);
            let clips = dice.roll(4) as i32;
            for body in brawl.fighters[0].bodies.clone() {
                brawl.fighters[0].punch_force_of(body).into_iter().for_each(|own| own.clips = clips);
            }
            for _ in 0..6 {
                let turned = stored_rotation(from_euler_degrees([dice.roll(1440) as f32 / 4.0, 0.0, 0.0]));
                brawl.fighters[0].aim.forward = turn_vector(turned, vec3(0.0, 0.0, 1.0));
                brawl.play_punch_sound(&mut stage, 0);
                for event in std::mem::take(&mut brawl.fighters[0].events) {
                    if let Event::PlayedOneShot(sound) = event {
                        told.say(format_args!("plays punch {}", sound.chosen));
                    }
                }
                for shake in std::mem::take(&mut brawl.fighters[0].shakes) {
                    told.say(format_args!("shakes {}", words(shake)));
                }
            }
        });
    }

    #[test]
    fn the_time_between_hits_passes_for_someone_who_lies_down() {
        let mut stage = Stage::new(&PhysicsSettings::default());
        let mut brawl = Brawl::new(puppet());
        brawl.join(&mut stage, Vec3::ZERO);
        brawl.fighters[0].info.since_fallen = -1.0;
        brawl.every_frame(&mut stage, Moment { seconds: 0.5, real_seconds: 0.5 });
        let hand = brawl.fighters[0].bodies[Limb::LeftHand as usize];
        let own = *brawl.fighters[0].punch_force_of(hand).expect("a hand can hit");
        assert_eq!((own.effect_cd, brawl.fighters[0].fighting.counter), (0.5, 0.0));
    }
}

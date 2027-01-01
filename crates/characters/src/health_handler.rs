use serde::{Deserialize, Serialize};
use sf_maps::managed::Record;
use sf_maps::{Result, UnityRandom};
use sf_physics::math::Vec3;
use sf_stage::{Coroutines, Stage, Yield};

use super::anatomy::{Anatomy, Limb};
use super::fighter::rig::{change_velocity, position};
use super::fighter::{Brawl, Event, Fighter, Statics};
use super::fighting::Fighting;
use super::{Clips, FromScript, RemoveAI, count};

const SAFE_AFTER_SPAWNING: f32 = 0.5;
pub const KILLING_BLOW: f32 = 666.666;
const DAMAGE_OF_THE_DEAD: f32 = 10_000.0;
const PLAYS_ON_FOR: f32 = 2.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HealthOptions {
    pub hp: f32,
    pub regenerates: bool,
}

impl Default for HealthOptions {
    fn default() -> Self {
        Self { hp: 100.0, regenerates: false }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DamageType {
    Punch,
    LocalDamage,
    Other,
}

impl DamageType {
    pub fn to_byte(self) -> u8 {
        match self {
            Self::Punch => 0,
            Self::LocalDamage => 1,
            Self::Other => 2,
        }
    }

    pub fn of_byte(byte: u8) -> Self {
        match byte {
            0 => Self::Punch,
            1 => Self::LocalDamage,
            _ => Self::Other,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Damage {
    pub damage: f32,
    pub damager: Option<usize>,
    pub dmg_type: DamageType,
    pub particles_toward: Option<Vec3>,
}

impl Damage {
    pub fn by_nobody(damage: f32) -> Self {
        Self { damage, damager: None, dmg_type: DamageType::Other, particles_toward: None }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct HealthHandler {
    pub health: f32,
    pub max_health: f32,
    pub since_damage: f32,
    pub has_weakness: bool,
    pub since_spawn: f32,
    pub boss_health_z: f32,
    pub first_death_flag: bool,
    death_flag_time: f64,
    since_lava_damage: f32,
    last_send: f32,
    pub death_clips: i32,
    pub fall_out_clips: i32,
    #[serde(skip)]
    pub can_be_killed_without_ownership: bool,
    #[serde(skip)]
    pub(crate) coroutines: Coroutines<()>,
}

impl FromScript for HealthHandler {
    const SCRIPT: &'static str = "HealthHandler";

    fn from_values(values: &Record) -> Result<Self> {
        let health = values.number("health")?;
        Ok(Self {
            since_spawn: values.number("sinceSpawn")?,
            boss_health_z: values.number("bossHealthZ")?,
            death_clips: count(values, "deathClips")?,
            fall_out_clips: count(values, "fallOutClips")?,
            ..Self::start(health, values.number("sinceDamage")?, values.flag("hasWeakness")?)
        })
    }
}

fn hundred_out_of(whole: f32) -> f64 {
    100.0 / f64::from(whole)
}

impl HealthHandler {
    pub(crate) fn start(health: f32, since_damage: f32, has_weakness: bool) -> Self {
        Self {
            health,
            max_health: health,
            since_damage,
            has_weakness,
            since_spawn: 0.0,
            boss_health_z: 100.0,
            first_death_flag: false,
            death_flag_time: 0.0,
            since_lava_damage: 1.0,
            last_send: 0.0,
            death_clips: 0,
            fall_out_clips: 0,
            can_be_killed_without_ownership: false,
            coroutines: Coroutines::default(),
        }
    }

    pub(crate) fn pass(&mut self, seconds: f32) {
        self.since_lava_damage += seconds;
        self.since_spawn += seconds;
        self.since_damage += seconds;
        self.coroutines.begin_a_frame(seconds);
    }

    pub(crate) fn update(fighter: &mut Fighter, anatomy: &Anatomy, stage: &mut Stage, statics: &Statics, seconds: f32) {
        const DEEPEST: f32 = -200.0;
        const NEAR_THE_DEEPEST: f32 = DEEPEST + 10.0;
        const REGENERATES_PER_SECOND: f32 = 10.0;
        fighter.health_handler.pass(seconds);
        if !fighter.controller.has_control {
            return;
        }
        let head = fighter.body(Limb::Head);
        if position(&stage.scene, head).y < NEAR_THE_DEEPEST
            && stage.scene.place_of_the_object(head).position.y < DEEPEST
        {
            Self::die(fighter, anatomy, stage, statics);
        }
        if statics.health.regenerates {
            let own = &mut fighter.health_handler;
            let healed = f64::from(seconds) * f64::from(REGENERATES_PER_SECOND);
            let healed = healed * hundred_out_of(own.boss_health_z) * hundred_out_of(statics.health.hp);
            own.health = ((f64::from(own.health) + healed) as f32).clamp(0.0, 100.0);
        }
    }

    pub(crate) fn lose(&mut self, damage: f32, is_dead: bool, statics: &Statics) -> Option<f32> {
        if is_dead || self.since_spawn < SAFE_AFTER_SPAWNING || self.health <= 0.0 || !statics.can_die {
            return None;
        }
        let damage = (f64::from(damage) * hundred_out_of(statics.health.hp)) as f32;
        let damage = (f64::from(damage) * hundred_out_of(self.boss_health_z)) as f32;
        self.health -= damage;
        self.wince();
        Some(damage)
    }

    fn wince(&mut self) {
        const BETWEEN_WINCES: f32 = 0.2;
        if self.since_damage > BETWEEN_WINCES {
            self.since_damage = 0.0;
        }
    }

    pub fn take_damage(brawl: &mut Brawl, stage: &mut Stage, target: usize, own: Damage) -> bool {
        const BETWEEN_SENDS: f32 = 0.2;
        let statics = brawl.statics(stage.side);
        let has_control = own.damager.is_none_or(|damager| brawl.fighters[damager].controller.has_control);
        if !has_control && own.dmg_type != DamageType::LocalDamage {
            return false;
        }
        let fighter = &mut brawl.fighters[target];
        let health = &mut fighter.health_handler;
        let Some(damage) = health.lose(own.damage, fighter.info.is_dead, &statics) else { return false };
        let killing_blow = health.health <= 0.0;
        if fighter.controller.is_ai {
            let reset = fighter.ai.as_ref().map(|ai| ai.reaction_hit_reset).filter(|reset| *reset != 0.0);
            fighter.fighting.counter = reset.unwrap_or(fighter.fighting.counter);
        }
        fighter.controller.damager = own.damager.or(fighter.controller.damager);
        fighter.grab_handler.weaken(damage);
        if !statics.is_network_match {
            let can_be_killed = fighter.controller.has_control || health.can_be_killed_without_ownership;
            if killing_blow && can_be_killed {
                if Self::die(fighter, &brawl.anatomy, stage, &statics) {
                    brawl.set_the_draws_of_the_end_aside(stage, target);
                }
                brawl.lay_what_was_dropped_by(&stage.scene, target);
                brawl.forget_the_spawned_weapons_if_it_is_over();
            }
        } else if killing_blow || statics.time - health.last_send > BETWEEN_SENDS {
            health.last_send = statics.time;
            let Damage { dmg_type, particles_toward, .. } = own;
            fighter.events.push(Event::UnitWasDamaged { damage, killing_blow, dmg_type, particles_toward });
        }
        if !statics.is_network_match {
            brawl.fighters[target].controller.on_take_damage(damage, brawl.time_since_level_load);
        }
        true
    }

    pub fn take_damage_from_network(
        brawl: &mut Brawl,
        stage: &mut Stage,
        target: usize,
        damage: f32,
        attacker: Option<usize>,
    ) {
        let statics = brawl.statics(stage.side);
        let is_own_blow = attacker.is_some_and(|attacker| brawl.fighters[attacker].controller.has_control);
        let fighter = &mut brawl.fighters[target];
        let own = &mut fighter.health_handler;
        if own.since_spawn < SAFE_AFTER_SPAWNING {
            return;
        }
        fighter.controller.damager = attacker;
        if !is_own_blow {
            own.health -= damage;
        }
        own.health = if damage == KILLING_BLOW { 0.0 } else { own.health.clamp(1.0, 999.0) };
        own.wince();
        fighter.grab_handler.weaken(damage);
        if own.health <= 0.0 {
            Self::die(fighter, &brawl.anatomy, stage, &statics);
            brawl.lay_what_was_dropped_by(&stage.scene, target);
            brawl.forget_the_spawned_weapons_if_it_is_over();
        }
        brawl.fighters[target].controller.on_take_damage(damage, brawl.time_since_level_load);
    }

    pub(crate) fn deal_lava_damage(brawl: &mut Brawl, stage: &mut Stage, target: usize, direction: Vec3) {
        const BURNS_AGAIN_AFTER: f32 = 0.3;
        const DAMAGE: f32 = 35.0;
        const THROWS_BY: f32 = 200.0;
        let fighter = &mut brawl.fighters[target];
        if fighter.health_handler.since_lava_damage < BURNS_AGAIN_AFTER {
            return;
        }
        let force = direction * THROWS_BY;
        fighter.events.push(Event::Burned { force });
        change_velocity(&mut stage.scene, fighter.body(Limb::Hip), force);
        fighter.health_handler.since_lava_damage = 0.0;
        Self::take_damage(brawl, stage, target, Damage::by_nobody(DAMAGE));
    }

    pub fn died_within_seconds(&self, unscaled_time: f64, seconds: f64) -> bool {
        unscaled_time - self.death_flag_time < seconds
    }

    pub(crate) fn forced_die(fighter: &mut Fighter, anatomy: &Anatomy, stage: &mut Stage, unscaled_time: f64) {
        fighter.info.is_dead = true;
        (fighter.health_handler.first_death_flag, fighter.health_handler.death_flag_time) = (true, unscaled_time);
        fighter.block_handler.end_block();
        fighter.tell_the_death();
        Fighting::drop_weapon_without_the_network(fighter, anatomy, stage);
    }

    pub(crate) fn fall_out(fighter: &mut Fighter, random: &mut UnityRandom) {
        fighter.play_one_shot(random, Clips::Deaths, fighter.health_handler.fall_out_clips, 1.0);
    }

    fn die(fighter: &mut Fighter, anatomy: &Anatomy, stage: &mut Stage, statics: &Statics) -> bool {
        if fighter.health_handler.since_spawn < SAFE_AFTER_SPAWNING || !statics.can_die || fighter.info.is_dead {
            return false;
        }
        fighter.info.is_dead = true;
        Fighting::drop_weapon(fighter, anatomy, stage);
        fighter.play_one_shot(&mut stage.random, Clips::Deaths, fighter.health_handler.death_clips, 1.0);
        if fighter.controller.is_ai {
            fighter.remove_ai.get_or_insert_with(RemoveAI::start);
            fighter.events.push(Event::LeftTheHoard);
            return false;
        }
        if statics.is_network_match {
            fighter.tell_the_death();
        }
        if statics.is_play_testing {
            fighter.health_handler.coroutines.wait(Yield::WaitForSeconds(PLAYS_ON_FOR), ());
            return false;
        }
        fighter.events.push(Event::Died);
        true
    }

    pub(crate) fn wait_then_exit_play_mode(fighter: &mut Fighter) {
        let due = fighter.health_handler.coroutines.due_after_the_updates();
        fighter.events.extend(due.into_iter().map(|()| Event::ExitedPlayMode));
    }
}

impl Fighter {
    fn tell_the_death(&mut self) {
        if self.controller.has_control {
            self.events.push(Event::UnitWasDamaged {
                damage: DAMAGE_OF_THE_DEAD,
                killing_blow: true,
                dmg_type: DamageType::Other,
                particles_toward: None,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use sf_stage::{Side, Stage};

    use super::{Damage, HealthHandler, HealthOptions, KILLING_BLOW};
    use crate::puppet::two_players;
    use crate::{Brawl, Event};

    fn reports(brawl: &mut Brawl, player: usize) -> Vec<(f32, bool)> {
        let events = brawl.fighters[player].events.drain(..);
        let told = events.filter_map(|event| match event {
            Event::UnitWasDamaged { damage, killing_blow, .. } => Some((damage, killing_blow)),
            _ => None,
        });
        told.collect()
    }

    fn hurt(brawl: &mut Brawl, stage: &mut Stage, player: usize, damage: f32) -> bool {
        HealthHandler::take_damage(brawl, stage, player, Damage::by_nobody(damage))
    }

    #[test]
    fn online_a_player_dies_only_when_the_death_comes_back() {
        let (mut stage, mut brawl) = two_players(true);
        assert!(hurt(&mut brawl, &mut stage, 0, 150.0));
        assert!(!hurt(&mut brawl, &mut stage, 0, 1.0));
        assert_eq!((reports(&mut brawl, 0), brawl.fighters[0].info.is_dead), (vec![(150.0, true)], false));
        HealthHandler::take_damage_from_network(&mut brawl, &mut stage, 0, KILLING_BLOW, Some(1));
        assert_eq!((brawl.fighters[0].info.is_dead, brawl.fighters[0].controller.damager), (true, Some(1)));
        assert_eq!(reports(&mut brawl, 0), [(10_000.0, true)]);
    }

    #[test]
    fn online_a_client_tells_of_damage_at_most_every_fifth_of_a_second() {
        let (mut stage, mut brawl) = two_players(true);
        for clock in [1.0, 1.1, 1.3] {
            brawl.clock = clock;
            assert!(hurt(&mut brawl, &mut stage, 1, 10.0));
        }
        assert_eq!(reports(&mut brawl, 1), [(10.0, false); 2]);
        assert_eq!(brawl.fighters[1].health_handler.health, 70.0);
    }

    #[test]
    fn a_blow_of_this_client_does_not_count_again_when_it_comes_back() {
        let (mut stage, mut brawl) = two_players(true);
        brawl.fighters[1].controller.has_control = false;
        for (attacker, left) in [(0, 100.0), (1, 60.0), (1, 20.0), (1, 1.0)] {
            HealthHandler::take_damage_from_network(&mut brawl, &mut stage, 1, 40.0, Some(attacker));
            assert_eq!(brawl.fighters[1].health_handler.health, left);
        }
        assert!(!brawl.fighters[1].info.is_dead);
    }

    #[test]
    fn someone_elsewhere_reports_their_own_blows() {
        let (mut stage, mut brawl) = two_players(true);
        brawl.fighters[1].controller.has_control = false;
        let blow = Damage { damager: Some(1), ..Damage::by_nobody(40.0) };
        assert!(!HealthHandler::take_damage(&mut brawl, &mut stage, 0, blow));
        assert_eq!(brawl.fighters[0].health_handler.health, 100.0);
    }

    #[test]
    fn more_health_makes_everyone_tougher() {
        let (_, mut brawl) = two_players(false);
        brawl.health_options = HealthOptions { hp: 200.0, regenerates: false };
        let statics = brawl.statics(Side::Alone);
        assert_eq!(brawl.fighters[0].health_handler.lose(30.0, false, &statics), Some(15.0));
    }
}

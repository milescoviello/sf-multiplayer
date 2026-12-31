use std::fmt;

use sf_game::Game;

use crate::aim::living_enemies;
use crate::outcome::{Outcome, fighter_in};
use crate::view::hip;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Habits {
    pub fights: u64,
    seconds: f64,
    seconds_with_a_weapon: f64,
    pub(crate) seconds_leaving_a_weapon: f64,
    damage_with_a_weapon: f64,
    damage_by_hand: f64,
    damage_taken: f64,
    kills: u64,
    deaths: u64,
    falls: u64,
    shots: u64,
    hits: u64,
    punches: u64,
    blocks: u64,
    weapons: u64,
    pub(crate) first_weapons: u64,
    degrees_off: f64,
    shots_with_a_target: u64,
}

impl Habits {
    pub(crate) fn note(&mut self, game: &Game, seat: usize, own: &Outcome, seconds_alive: f32) {
        let fighter = fighter_in(game, seat);
        self.seconds += f64::from(seconds_alive);
        self.seconds_with_a_weapon += if fighter.held.is_some() { f64::from(seconds_alive) } else { 0.0 };
        let damage = if fighter.held.is_some() { &mut self.damage_with_a_weapon } else { &mut self.damage_by_hand };
        *damage += f64::from(own.damage_dealt);
        self.damage_taken += f64::from(own.damage_taken);
        self.kills += u64::from(own.kills);
        self.deaths += u64::from(own.deaths);
        self.falls += u64::from(own.falls);
        self.shots += u64::from(own.shots);
        self.hits += u64::from(own.hits);
        self.punches += u64::from(own.punches);
        self.blocks += u64::from(own.blocks);
        self.weapons += u64::from(own.weapons);
        if own.shots > 0
            && let Some(degrees) = degrees_off(game, seat)
        {
            self.degrees_off += f64::from(degrees);
            self.shots_with_a_target += 1;
        }
    }

    pub(crate) fn add(&mut self, other: &Self) {
        self.fights += other.fights;
        self.seconds += other.seconds;
        self.seconds_with_a_weapon += other.seconds_with_a_weapon;
        self.seconds_leaving_a_weapon += other.seconds_leaving_a_weapon;
        self.damage_with_a_weapon += other.damage_with_a_weapon;
        self.damage_by_hand += other.damage_by_hand;
        self.damage_taken += other.damage_taken;
        self.kills += other.kills;
        self.deaths += other.deaths;
        self.falls += other.falls;
        self.shots += other.shots;
        self.hits += other.hits;
        self.punches += other.punches;
        self.blocks += other.blocks;
        self.weapons += other.weapons;
        self.first_weapons += other.first_weapons;
        self.degrees_off += other.degrees_off;
        self.shots_with_a_target += other.shots_with_a_target;
    }
}

fn degrees_off(game: &Game, seat: usize) -> Option<f32> {
    let from = hip(game, seat).0;
    let aim = fighter_in(game, seat).aim.forward;
    let angles = living_enemies(game, seat).into_iter().map(|enemy| {
        let away = hip(game, enemy).0 - from;
        let (across, along) = (aim.y * away.z - aim.z * away.y, aim.y * away.y + aim.z * away.z);
        across.atan2(along).abs().to_degrees()
    });
    angles.min_by(f32::total_cmp)
}

impl Habits {
    pub fn damage_per_fight(&self) -> f64 {
        (self.damage_with_a_weapon + self.damage_by_hand) / self.fights.max(1) as f64
    }

    pub fn numbers(&self) -> [f64; 7] {
        let share = |part: f64, whole: f64| if whole > 0.0 { part / whole } else { 0.0 };
        let per_fight = |count: u64| share(count as f64, self.fights as f64);
        [
            share(self.seconds_with_a_weapon, self.seconds),
            share(self.hits as f64, self.shots as f64),
            share(self.degrees_off, self.shots_with_a_target as f64),
            per_fight(self.punches),
            per_fight(self.blocks),
            per_fight(self.weapons),
            per_fight(self.falls),
        ]
    }
}

impl fmt::Display for Habits {
    fn fmt(&self, to: &mut fmt::Formatter) -> fmt::Result {
        let share = |part: f64, whole: f64| if whole > 0.0 { part / whole } else { 0.0 };
        let per_fight = |count: u64| share(count as f64, self.fights as f64);
        writeln!(
            to,
            "  per fight: {:.2} kills, {:.2} deaths, {:.2} of them falls, {:.1} s alive",
            per_fight(self.kills),
            per_fight(self.deaths),
            per_fight(self.falls),
            share(self.seconds, self.fights as f64)
        )?;
        writeln!(
            to,
            "  per fight: {:.2} weapons, {:.2} times the first one, {:.1} shots, {:.1} punches landed, {:.2} blocks",
            per_fight(self.weapons),
            per_fight(self.first_weapons),
            per_fight(self.shots),
            per_fight(self.punches),
            per_fight(self.blocks)
        )?;
        writeln!(
            to,
            "  damage per fight: {:.0} with a weapon, {:.0} by hand, {:.0} taken",
            share(self.damage_with_a_weapon, self.fights as f64),
            share(self.damage_by_hand, self.fights as f64),
            share(self.damage_taken, self.fights as f64)
        )?;
        write!(
            to,
            "  {:.0} % of the time with a weapon, {:.0} % without while one lies there, {:.0} % of the shots hit, aim {:.0} degrees off when it shoots",
            100.0 * share(self.seconds_with_a_weapon, self.seconds),
            100.0 * share(self.seconds_leaving_a_weapon, self.seconds),
            100.0 * share(self.hits as f64, self.shots as f64),
            share(self.degrees_off, self.shots_with_a_target as f64)
        )
    }
}

use std::fmt;

use sf_characters::Limb;
use sf_game::{Game, PlayerReward};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Habits {
    pub fights: u64,
    frames: u64,
    frames_with_a_weapon: u64,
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
    degrees_off: f64,
    shots_with_a_target: u64,
}

impl Habits {
    pub(crate) fn note(&mut self, game: &Game, seat: usize, own: &PlayerReward) {
        let players = &game.controller_handler.players;
        let fighter = &game.brawl.fighters[players[seat].fighter];
        self.frames += u64::from(!fighter.info.is_dead);
        self.frames_with_a_weapon += u64::from(!fighter.info.is_dead && fighter.held.is_some());
        let damage = if fighter.held.is_some() { &mut self.damage_with_a_weapon } else { &mut self.damage_by_hand };
        *damage += f64::from(own.damage_dealt);
        self.damage_taken += f64::from(own.damage_taken);
        self.kills += u64::from(own.kills);
        self.deaths += u64::from(own.deaths);
        self.falls += u64::from(own.falls);
        self.shots += u64::from(own.bullets_shot);
        self.hits += u64::from(own.bullets_hit);
        self.punches += u64::from(own.punches_landed);
        self.blocks += u64::from(own.blocks);
        self.weapons += u64::from(own.weapons_picked_up);
        if own.bullets_shot > 0
            && let Some(degrees) = degrees_off(game, seat)
        {
            self.degrees_off += f64::from(degrees);
            self.shots_with_a_target += 1;
        }
    }

    pub(crate) fn add(&mut self, other: &Self) {
        self.fights += other.fights;
        self.frames += other.frames;
        self.frames_with_a_weapon += other.frames_with_a_weapon;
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
        self.degrees_off += other.degrees_off;
        self.shots_with_a_target += other.shots_with_a_target;
    }
}

fn degrees_off(game: &Game, seat: usize) -> Option<f32> {
    let players = &game.controller_handler.players;
    let hip = |fighter: usize| {
        let body = game.brawl.fighters[fighter].bodies[Limb::Hip as usize];
        game.stage.scene.bodies[body].center_to_world.position
    };
    let own = players[seat].fighter;
    let aim = game.brawl.fighters[own].aim.forward;
    let others = players.iter().filter(|player| player.fighter != own);
    let living = others.filter(|player| !game.brawl.fighters[player.fighter].info.is_dead);
    let angles = living.map(|player| {
        let away = hip(player.fighter) - hip(own);
        let (across, along) = (aim.y * away.z - aim.z * away.y, aim.y * away.y + aim.z * away.z);
        across.atan2(along).abs().to_degrees()
    });
    angles.min_by(f32::total_cmp)
}

impl fmt::Display for Habits {
    fn fmt(&self, to: &mut fmt::Formatter) -> fmt::Result {
        let share = |part: f64, whole: f64| if whole > 0.0 { part / whole } else { 0.0 };
        let per_fight = |count: u64| share(count as f64, self.fights as f64);
        let percent = |part: u64, whole: u64| 100.0 * share(part as f64, whole as f64);
        writeln!(
            to,
            "  per fight: {:.2} kills, {:.2} deaths, {:.2} of them falls, {:.1} s alive",
            per_fight(self.kills),
            per_fight(self.deaths),
            per_fight(self.falls),
            per_fight(self.frames) / 60.0
        )?;
        writeln!(
            to,
            "  per fight: {:.2} weapons, {:.1} shots, {:.1} punches landed, {:.2} blocks",
            per_fight(self.weapons),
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
            "  {:.0} % of the time with a weapon, {:.0} % of the shots hit, aim {:.0} degrees off when it shoots",
            percent(self.frames_with_a_weapon, self.frames),
            percent(self.hits, self.shots),
            share(self.degrees_off, self.shots_with_a_target as f64)
        )
    }
}

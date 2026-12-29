use std::hash::{Hash, Hasher};

use sf_characters::CharacterStats;

use crate::game::{Game, Happening};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerReward {
    pub damage_dealt: f32,
    pub damage_taken: f32,
    pub kills: u32,
    pub deaths: u32,
    pub falls: u32,
    pub bullets_hit: u32,
    pub bullets_missed: u32,
    pub bullets_shot: u32,
    pub blocks: u32,
    pub punches_landed: u32,
    pub weapons_picked_up: u32,
    pub round_won: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reward {
    pub players: Vec<PlayerReward>,
}

pub(crate) fn calculate(game: &Game, health_before: &[f32], stats_before: &[CharacterStats]) -> Reward {
    let mut reward = Reward { players: vec![PlayerReward::default(); game.controller_handler.players.len()] };
    let player_index =
        |fighter: usize| game.controller_handler.players.iter().position(|player| player.fighter == fighter);
    let mut damage_taken = vec![0.0; game.brawl.fighters.len()];
    for (index, fighter) in game.brawl.fighters.iter().enumerate() {
        let current = fighter.health_handler.health;
        let before = health_before.get(index).copied().unwrap_or(current);
        damage_taken[index] = (before - current).max(0.0);
        if let Some(index) = player_index(index) {
            reward.players[index].damage_taken = damage_taken[index];
        }
    }
    for (index, fighter) in game.brawl.fighters.iter().enumerate() {
        let before = stats_before.get(index).copied().unwrap_or(fighter.stats);
        let stats = fighter.stats;
        if let Some(player) = player_index(index) {
            let own = &mut reward.players[player];
            own.kills = stats.kills.saturating_sub(before.kills);
            own.deaths = stats.deaths.saturating_sub(before.deaths);
            own.falls = stats.falls.saturating_sub(before.falls);
            own.bullets_hit = stats.bullets_hit.saturating_sub(before.bullets_hit);
            own.bullets_missed = stats.bullets_missed.saturating_sub(before.bullets_missed);
            own.bullets_shot = stats.bullets_shot.saturating_sub(before.bullets_shot);
            own.blocks = stats.blocks.saturating_sub(before.blocks);
            own.punches_landed = stats.punches_landed.saturating_sub(before.punches_landed);
            own.weapons_picked_up = stats.weapons_picked_up.saturating_sub(before.weapons_picked_up);
        }
        if let Some(damager) = fighter.controller.damager
            && let Some(killer) = player_index(damager)
        {
            reward.players[killer].damage_dealt += damage_taken[index];
        }
    }
    for happening in &game.happened {
        if let Happening::Won { winner: Some(winner), .. } = happening
            && let Some(player) = player_index(*winner)
        {
            reward.players[player].round_won = true;
        }
    }
    reward
}

pub(crate) fn hash_stats(stats: &CharacterStats, hasher: &mut impl Hasher) {
    stats.wins.hash(hasher);
    stats.kills.hash(hasher);
    stats.deaths.hash(hasher);
    stats.suicides.hash(hasher);
    stats.falls.hash(hasher);
    stats.crown_steals.hash(hasher);
    stats.bullets_hit.hash(hasher);
    stats.bullets_missed.hash(hasher);
    stats.bullets_shot.hash(hasher);
    stats.blocks.hash(hasher);
    stats.punches_landed.hash(hasher);
    stats.weapons_picked_up.hash(hasher);
}

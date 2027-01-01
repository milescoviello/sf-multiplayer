use std::collections::VecDeque;

use crate::actions::Choice;
use crate::aim::{Aims, NEAREST_ENEMY, aims, living_enemies, turned};
use crate::arena::Arena;
use crate::instinct::{LEFT, RIGHT, ahead, instinct};
use crate::outcome::fighter_in;
use crate::view::hip;

const ACROSS: usize = 0;
const JUMPS: usize = 2;
const PUNCHES: usize = 3;
const THROWS: usize = 4;
const BLOCKS: usize = 5;
const TARGET: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Style {
    pub reacts_after_decisions: usize,
    pub degrees_off: f32,
    pub blocks: f32,
    pub jumps: f32,
    pub spams: f32,
    pub throws: f32,
    pub keeps_away: f32,
    pub waits_within: f32,
    pub flees_from_weapons: bool,
    pub range_when_armed: f32,
    pub range_when_bare_handed: f32,
    pub lets_others_fight: bool,
}

pub struct Rival {
    style: Style,
    random: fastrand::Rng,
    decisions: usize,
    is_alert: bool,
    degrees_off: f32,
    waiting: VecDeque<Choice>,
}

// How a person won 5 of the first 15 rounds against the bot: hardly a punch, 419 of 441 damage with a gun from 6 to 30 away.
const GUNNER: Style = Style {
    reacts_after_decisions: 4,
    degrees_off: 3.0,
    blocks: 0.4,
    jumps: 0.03,
    spams: 0.0,
    throws: 0.0,
    keeps_away: 0.0,
    waits_within: 0.0,
    flees_from_weapons: true,
    range_when_armed: 14.0,
    range_when_bare_handed: 7.0,
    lets_others_fight: false,
};

// A person won 17 of 54 rounds against two bots: most of the damage the bots took came from each other, while the person stood far
// away and came for the one that was left.
const VULTURE: Style = Style {
    reacts_after_decisions: 4,
    degrees_off: 3.0,
    blocks: 0.5,
    jumps: 0.03,
    spams: 0.0,
    throws: 0.0,
    keeps_away: 0.0,
    waits_within: 0.0,
    flees_from_weapons: false,
    range_when_armed: 10.0,
    range_when_bare_handed: 0.0,
    lets_others_fight: true,
};

impl Style {
    fn draw(random: &mut fastrand::Rng) -> Self {
        let mut up_to = |most: f32| most * random.f32();
        let (degrees_off, blocks, jumps) = (up_to(8.0), up_to(1.0), up_to(0.08));
        let (spams, throws, keeps_away, waits_within) = (up_to(1.0), up_to(0.04), up_to(12.0), up_to(9.0));
        let has = |share: f32, value: f32, random: &mut fastrand::Rng| if random.f32() < share { value } else { 0.0 };
        Self {
            reacts_after_decisions: random.usize(0..=7),
            degrees_off,
            blocks,
            jumps: has(0.5, jumps, random),
            spams: has(0.3, spams, random),
            throws: has(0.4, throws, random),
            keeps_away: has(0.3, keeps_away, random),
            waits_within: has(0.2, waits_within, random),
            flees_from_weapons: random.f32() < 0.3,
            range_when_armed: 0.0,
            range_when_bare_handed: 0.0,
            lets_others_fight: false,
        }
    }
}

impl Rival {
    pub fn draw(random: &mut fastrand::Rng) -> Self {
        const SHARE_OF_GUNNERS: f32 = 0.4;
        const SHARE_OF_VULTURES: f32 = 0.2;
        let place = random.f32();
        if place < SHARE_OF_GUNNERS {
            return Self::gunner(random);
        }
        if place < SHARE_OF_GUNNERS + SHARE_OF_VULTURES {
            return Self::with(VULTURE, random);
        }
        Self::with(Style::draw(random), random)
    }

    pub fn gunner(random: &mut fastrand::Rng) -> Self {
        let mut near = |value: f32| value * (0.5 + random.f32());
        let style = Style {
            degrees_off: near(GUNNER.degrees_off),
            blocks: near(GUNNER.blocks),
            jumps: near(GUNNER.jumps),
            range_when_armed: near(GUNNER.range_when_armed),
            range_when_bare_handed: near(GUNNER.range_when_bare_handed),
            ..GUNNER
        };
        Self::with(style, random)
    }

    fn with(style: Style, random: &mut fastrand::Rng) -> Self {
        Self { style, random: random.fork(), decisions: 0, is_alert: false, degrees_off: 0.0, waiting: VecDeque::new() }
    }

    pub fn choose(&mut self, arena: &Arena, seat: usize) -> (Choice, Aims) {
        const DECISIONS_IN_ONE_MOOD: usize = 8;
        if self.decisions.is_multiple_of(DECISIONS_IN_ONE_MOOD) {
            self.is_alert = self.random.f32() < self.style.blocks;
            self.degrees_off = self.style.degrees_off * (2.0 * self.random.f32() - 1.0);
        }
        self.decisions += 1;
        let choice = self.in_my_style(arena, seat);
        let aims = aims(&arena.game, seat).map(|aim| turned(aim, self.degrees_off));
        self.waiting.push_back(choice);
        if self.waiting.len() <= self.style.reacts_after_decisions {
            return (Choice::default(), aims);
        }
        (self.waiting.pop_front().unwrap_or(choice), aims)
    }

    fn in_my_style(&mut self, arena: &Arena, seat: usize) -> Choice {
        let Choice(mut acts) = instinct(&arena.game, &arena.eyes, seat);
        let Some(enemy) = living_enemies(&arena.game, seat).first().copied() else { return Choice(acts) };
        let (me, other) = (fighter_in(&arena.game, seat), fighter_in(&arena.game, enemy));
        let away = hip(&arena.game, enemy).0 - hip(&arena.game, seat).0;
        let (distance, back) = (away.y.hypot(away.z), if away.z > 0.0 { RIGHT } else { LEFT });
        let is_outgunned = self.style.flees_from_weapons && me.held.is_none() && other.held.is_some();
        let sees_a_weapon = arena.eyes.routes.ways(&arena.game, seat).to_a_weapon.is_some();
        let range = match &me.held {
            Some(_) => self.style.range_when_armed,
            None if sees_a_weapon => 0.0,
            None => self.style.range_when_bare_handed,
        };
        let range = if self.style.lets_others_fight { range.max(away_from_a_fight(arena, seat)) } else { range };
        if distance < self.style.keeps_away.max(range) || is_outgunned && !sees_a_weapon {
            let (is_gap, is_wall) = arena.eyes.view().map_or((false, false), |view| ahead(&view.rays[seat], back));
            acts[ACROSS] = if is_gap { 0 } else { back };
            acts[JUMPS] = u8::from(is_wall);
        } else if me.held.is_none() && distance < self.style.waits_within {
            acts[ACROSS] = 0;
        }
        if !self.is_alert {
            acts[BLOCKS] = 0;
        }
        if self.random.f32() < self.style.jumps {
            acts[JUMPS] = 1;
        }
        let is_clear = arena.eyes.view().is_some_and(|view| view.is_clear[seat][enemy]);
        if self.style.range_when_armed > 0.0 && me.held.is_some() && is_clear {
            (acts[PUNCHES], acts[TARGET], acts[THROWS]) = (1, NEAREST_ENEMY as u8, 0);
        }
        if self.random.f32() < self.style.spams {
            (acts[PUNCHES], acts[TARGET]) = (1 - acts[BLOCKS], NEAREST_ENEMY as u8);
        }
        if me.held.is_some() && self.random.f32() < self.style.throws {
            acts[THROWS] = 1;
        }
        Choice(acts)
    }
}

fn away_from_a_fight(arena: &Arena, seat: usize) -> f32 {
    const OUT_OF_REACH: f32 = 11.0;
    const ALMOST_DEAD: f32 = 35.0;
    let enemies = living_enemies(&arena.game, seat);
    let is_easy = |enemy: &usize| fighter_in(&arena.game, *enemy).health_handler.health < ALMOST_DEAD;
    if enemies.len() < 2 || enemies.first().is_some_and(is_easy) { 0.0 } else { OUT_OF_REACH }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use sf_game::invented::files;

    use super::away_from_a_fight;
    use crate::arena::Arena;
    use crate::eyes::Eyes;
    use crate::settings::Settings;
    use crate::starts::Starts;

    #[test]
    fn a_vulture_waits_while_two_fight_and_comes_for_the_weak_and_the_last() {
        let random = &mut fastrand::Rng::with_seed(3);
        let wait = |players: usize, health: f32, random: &mut fastrand::Rng| {
            let starts = Starts::new(&Arc::new(files()), &[(players, 1)], 1, random).expect("starts");
            let mut game = starts.choose(players, random).expect("a fight");
            for seat in 1..players {
                let fighter = game.controller_handler.players[seat].fighter;
                game.brawl.fighters[fighter].health_handler.health = health;
            }
            away_from_a_fight(&Arena::around(game, &Settings::default(), Eyes::default(), 60.0, 5), 0)
        };
        assert!(wait(3, 100.0, random) > 5.0);
        assert!(wait(3, 20.0, random) <= 0.0 && wait(2, 100.0, random) <= 0.0);
    }
}

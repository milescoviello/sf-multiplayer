use std::collections::VecDeque;

use sf_characters::Input;
use sf_game::{Controls, Game};
use sf_physics::math::{Quat, vec3};

use crate::actions::{Choice, Hands, Urge};
use crate::aim::{Aims, DIRECTIONS, aims};
use crate::dodge::ways_that_hurt;
use crate::eyes::Eyes;
use crate::habits::Habits;
use crate::instinct::{Drive, driven, guards_against, instinct, may_throw, trigger};
use crate::outcome::{Before, Outcome, fighter_in, winner};
use crate::rules::{Pace, Rules};
use crate::settings::{RewardSettings, Settings};
use crate::sight;
use crate::starts::Starts;
use crate::thinker::Moment;

#[derive(Clone)]
pub struct Arena {
    settings: Settings,
    pub game: Game,
    pub rules: Rules,
    pub players: usize,
    random: fastrand::Rng,
    waiting: Vec<VecDeque<Input>>,
    pub eyes: Eyes,
    pub are_people: Vec<bool>,
    seconds_in_this_fight: f32,
    seconds_until_the_next_decision: f32,
    share_of_a_bullet: Vec<f32>,
    was_a_weapon_taken: bool,
    weapons_paid: usize,
    pub frames: u64,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Turn {
    pub rewards: Vec<f32>,
    pub habits: Vec<Habits>,
    pub ending: Option<Ending>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ending {
    Won(usize),
    Undecided,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Situation {
    BothArmed,
    OneArmed,
    Weak,
    RaceForAWeapon,
}

impl Arena {
    pub fn new(starts: &Starts, settings: &Settings, players: usize, seed: u64) -> Result<Self, String> {
        let mut random = fastrand::Rng::with_seed(seed);
        let game = starts.choose(players, &mut random)?;
        sight::check(&game)?;
        let mut own = Self {
            settings: *settings,
            game,
            rules: Rules::default(),
            players,
            random,
            waiting: vec![],
            eyes: Eyes::default(),
            are_people: vec![false; players],
            seconds_in_this_fight: 0.0,
            seconds_until_the_next_decision: 0.0,
            share_of_a_bullet: vec![0.0; players],
            was_a_weapon_taken: false,
            weapons_paid: 0,
            frames: 0,
        };
        own.prepare()?;
        Ok(own)
    }

    pub fn around(game: Game, settings: &Settings, eyes: Eyes, frames_a_second: f32, seed: u64) -> Self {
        let players = game.controller_handler.players.len();
        Self {
            settings: *settings,
            rules: Rules::of(&game, Pace { frames_a_second, unevenness: 0.0 }),
            game,
            players,
            random: fastrand::Rng::with_seed(seed),
            waiting: vec![VecDeque::new(); players],
            eyes,
            are_people: vec![false; players],
            seconds_in_this_fight: 0.0,
            seconds_until_the_next_decision: 0.0,
            share_of_a_bullet: vec![0.0; players],
            was_a_weapon_taken: false,
            weapons_paid: 0,
            frames: 0,
        }
    }

    pub fn pass_at_most(&mut self, frames_a_second: f32) {
        let before = self.rules.pace.frames_a_second;
        if before <= frames_a_second {
            return;
        }
        self.rules.pace = Pace { frames_a_second, unevenness: 0.0 };
        for waiting in &mut self.waiting {
            let count = (waiting.len() as f32 * frames_a_second / before).round() as usize;
            *waiting = (0..count).map(|place| waiting[place * waiting.len() / count]).collect();
        }
    }

    pub fn begin_again(&mut self, starts: &Starts) -> Result<(), String> {
        self.game = starts.choose(self.players, &mut self.random)?;
        self.prepare()
    }

    fn prepare(&mut self) -> Result<(), String> {
        let weapons = self.game.weapon_selection_handler.weapons.len();
        self.rules = Rules::draw(&self.settings.matches, weapons, &mut self.random);
        self.rules.apply(&mut self.game)?;
        if self.random.f32() < self.settings.matches.share_of_situations {
            let situations = [
                Situation::RaceForAWeapon,
                Situation::RaceForAWeapon,
                Situation::BothArmed,
                Situation::OneArmed,
                Situation::Weak,
            ];
            let place = self.random.usize(..situations.len());
            self.set_up(situations[place]);
        }
        let Rules { delays, pace, .. } = &self.rules;
        let waiting = |seat: usize| vec![Input::default(); pace.frames_of_a_delay(delays[seat])].into();
        self.waiting = (0..self.players).map(waiting).collect();
        self.eyes.forget(&mut self.game);
        (self.seconds_in_this_fight, self.seconds_until_the_next_decision) = (0.0, 0.0);
        (self.was_a_weapon_taken, self.weapons_paid) = (false, 0);
        Ok(())
    }

    fn set_up(&mut self, situation: Situation) {
        let lucky = self.random.usize(..self.players);
        for seat in 0..self.players {
            let fighter = self.game.controller_handler.players[seat].fighter;
            match situation {
                Situation::BothArmed => self.arm(fighter),
                Situation::OneArmed if seat == lucky => self.arm(fighter),
                Situation::Weak if seat == lucky || self.random.bool() => {
                    self.game.brawl.fighters[fighter].health_handler.health = 5.0 + 60.0 * self.random.f32();
                }
                _ => {}
            }
        }
        if situation == Situation::RaceForAWeapon
            && let Some(weapon) = self.a_weapon()
        {
            const WIDEST: f32 = 8.0;
            const HEIGHT: f32 = 8.0;
            let height = HEIGHT * self.game.manager.last_applied_scale;
            let at = vec3(0.0, height, WIDEST * (2.0 * self.random.f32() - 1.0));
            self.game.brawl.drop_from_the_sky(&mut self.game.stage, weapon, at, Quat::IDENTITY);
        }
    }

    fn a_weapon(&mut self) -> Option<usize> {
        let Game { weapon_selection_handler, stage, .. } = &mut self.game;
        weapon_selection_handler.get_random_weapon_index(&mut stage.random).map(usize::from)
    }

    fn arm(&mut self, fighter: usize) {
        if let Some(weapon) = self.a_weapon() {
            self.game.hand_over(fighter, weapon);
        }
    }

    pub fn hand_a_gun_to(&mut self, seat: usize) {
        const FEWEST_BULLETS: i64 = 5;
        const MOST_BULLETS: i64 = 200;
        let armory = self.game.brawl.anatomy.armory.iter().enumerate();
        let guns = armory.filter(|(_, own)| own.settings.is_gun && own.shot.is_some());
        let guns: Vec<usize> = guns
            .filter(|(_, own)| (FEWEST_BULLETS..=MOST_BULLETS).contains(&own.settings.start_bullets))
            .map(|(weapon, _)| weapon)
            .collect();
        if fighter_in(&self.game, seat).held.is_none() && !guns.is_empty() {
            let gun = guns[self.random.usize(..guns.len())];
            self.game.hand_over(self.game.controller_handler.players[seat].fighter, gun);
            self.eyes.forget(&mut self.game);
        }
    }

    pub fn urge(&self, seat: usize) -> Urge {
        Urge {
            before: self.eyes.last_choice(seat),
            instinct: instinct(&self.game, &self.eyes, seat),
            may_throw: may_throw(&self.game, &self.eyes, seat),
            trigger: trigger(&self.game, &self.eyes, seat),
            guards_against: guards_against(&self.game, &self.eyes, seat),
            hurts_across: self.eyes.view().map_or([false; 3], |view| ways_that_hurt(&self.game, view, seat)),
        }
    }

    pub fn driven(&self, drive: Drive, seat: usize) -> Choice {
        driven(drive, &self.game, &self.eyes, seat)
    }

    pub fn discount(&self) -> f32 {
        self.settings.learning.discount
    }

    pub fn is_alive(&self, seat: usize) -> bool {
        !fighter_in(&self.game, seat).info.is_dead
    }

    pub fn look(&self, seat: usize, out: &mut [f32]) -> Aims {
        self.as_its_owner_aims(seat, self.eyes.look(&self.game, &self.rules, seat, out))
    }

    fn as_its_owner_aims(&self, seat: usize, aims: Aims) -> Aims {
        if self.are_people[seat] { aims.like_a_person() } else { aims }
    }

    fn frame(&mut self, choices: &[Choice], aims: &[Aims], is_first_frame: bool) -> Vec<Outcome> {
        let seconds = self.rules.pace.seconds_of_a_frame(&mut self.random);
        self.seconds_in_this_fight += seconds;
        self.seconds_until_the_next_decision -= seconds;
        let players = &self.game.controller_handler.players;
        let hands = (0..self.players).map(|seat| Hands::of(&self.game, seat, seconds, (&choices[seat], &aims[seat])));
        let inputs = self.waiting.iter_mut().zip(choices.iter().zip(aims).zip(hands)).zip(players);
        let inputs = inputs.map(|((waiting, ((choice, aims), hands)), player)| {
            waiting.push_back(choice.input(aims, is_first_frame, hands));
            (player.device, waiting.pop_front().unwrap_or_default())
        });
        let controls = Controls { pressed: vec![], inputs: inputs.collect() };
        let before = Before::of(&self.game);
        self.game.frame(seconds, &controls);
        self.frames += 1;
        before.outcomes(&self.game)
    }

    pub fn pass(&mut self, choices: &[Choice], aims: &[Aims], seconds: f32, is_new: bool) -> bool {
        const ALMOST: f32 = 1e-4;
        let (until, mut is_first_frame) = (self.seconds_in_this_fight + seconds, is_new);
        while self.seconds_in_this_fight < until - ALMOST {
            self.frame(choices, aims, is_first_frame);
            is_first_frame = false;
            if winner(&self.game).is_some() {
                return false;
            }
        }
        true
    }

    pub fn moment(self, (known, aimed): (&[Choice], &[Aims]), seat: usize, seconds: f32) -> Moment {
        let seconds_per_decision = self.settings.seconds_per_decision();
        let now = |other: usize| {
            let has_reflexes = !self.are_people[other];
            if other == seat {
                known[seat]
            } else {
                Choice::seen(&self.game, other, seconds_per_decision, has_reflexes)
            }
        };
        let choices = (0..self.players).map(now).collect();
        let sight = |other: usize| {
            if other == seat { aimed[seat] } else { self.as_its_owner_aims(other, aims(&self.game, other)) }
        };
        let aims = (0..self.players).map(sight).collect();
        Moment { choices, aims, seconds, is_new: false, arena: self }
    }

    pub fn note(&mut self, choices: &[Choice]) {
        self.eyes.note(&mut self.game, choices);
        self.seconds_until_the_next_decision = 0.0;
    }

    pub fn whole_frames_in(&self, seconds: f32) -> f32 {
        (seconds * self.rules.pace.frames_a_second).round() / self.rules.pace.frames_a_second
    }

    pub fn seconds_per_decision(&self) -> f32 {
        self.settings.seconds_per_decision()
    }

    pub fn step(&mut self, choices: &[Choice], aims: &[Aims]) -> Turn {
        const ALMOST: f32 = 1e-4;
        let mut turn =
            Turn { rewards: vec![0.0; self.players], habits: vec![Habits::default(); self.players], ending: None };
        let before = self.promises();
        let mut is_first_frame = true;
        self.seconds_until_the_next_decision =
            (self.seconds_until_the_next_decision + self.settings.seconds_per_decision()).max(0.0);
        while is_first_frame || self.seconds_until_the_next_decision > ALMOST {
            let was_alive: Vec<bool> = (0..self.players).map(|seat| self.is_alive(seat)).collect();
            let leaves_one: Vec<bool> =
                (0..self.players).map(|seat| self.eyes.routes.leaves_a_weapon(&self.game, seat)).collect();
            let before = self.seconds_in_this_fight;
            self.note_the_magazines();
            let outcomes = self.frame(choices, aims, is_first_frame);
            let seconds = self.seconds_in_this_fight - before;
            is_first_frame = false;
            let lost: f32 = outcomes.iter().map(|outcome| outcome.damage_taken).sum();
            // Whoever throws a weapon and takes it again is not paid twice.
            let is_paid = self.weapons_paid < self.eyes.routes.weapons_given();
            let magazine = |seat: usize| if is_paid { self.magazine_taken(seat, &outcomes[seat]) } else { 0.0 };
            let taken: Vec<f32> = (0..self.players).map(magazine).collect();
            self.weapons_paid += taken.iter().filter(|share| **share > 0.0).count();
            let all_taken: f32 = taken.iter().sum();
            for (seat, outcome) in outcomes.iter().enumerate() {
                let lost_by_others = (lost - outcome.damage_taken) / (self.players - 1) as f32;
                let gained = f32::midpoint(outcome.damage_dealt, lost_by_others) - outcome.damage_taken;
                let wasted = (outcome.shots as f32 - outcome.hits as f32) * self.share_of_a_bullet[seat];
                let taken_by_others = (all_taken - taken[seat]) / (self.players - 1) as f32;
                turn.rewards[seat] += worth(outcome, gained, &self.settings.reward)
                    - wasted * self.settings.reward.wasted_magazine
                    + (taken[seat] - taken_by_others) * self.settings.reward.weapon;
                let seconds = if was_alive[seat] { seconds } else { 0.0 };
                turn.habits[seat].note(&self.game, seat, outcome, seconds);
                turn.habits[seat].seconds_leaving_a_weapon += if leaves_one[seat] { f64::from(seconds) } else { 0.0 };
            }
            if !self.was_a_weapon_taken
                && let Some(first) = outcomes.iter().position(|own| own.weapons > 0)
            {
                self.was_a_weapon_taken = true;
                turn.habits[first].first_weapons += 1;
            }
            turn.ending = winner(&self.game).map(|winner| winner.map_or(Ending::Undecided, Ending::Won));
            if turn.ending.is_some() {
                break;
            }
        }
        self.eyes.note(&mut self.game, choices);
        if turn.ending.is_none() && self.seconds_in_this_fight > self.settings.longest_fight_seconds {
            for seat in (0..self.players).filter(|seat| self.is_alive(*seat)) {
                turn.rewards[seat] -= self.settings.reward.undecided;
            }
            turn.ending = Some(Ending::Undecided);
        }
        let discount = self.settings.learning.discount;
        let after = if turn.ending.is_some() { vec![0.0; self.players] } else { self.promises() };
        for ((reward, before), now) in turn.rewards.iter_mut().zip(before).zip(after) {
            *reward += discount * now - before;
        }
        turn
    }

    fn magazine_taken(&self, seat: usize, outcome: &Outcome) -> f32 {
        let held = fighter_in(&self.game, seat).held.as_ref().filter(|_| outcome.weapons > 0);
        held.map_or(0.0, |held| {
            let most = self.game.brawl.anatomy.armory[held.weapon].settings.start_bullets.max(1) as f32;
            (held.bullets_left() as f32 / most).clamp(0.0, 1.0)
        })
    }

    fn note_the_magazines(&mut self) {
        for (seat, share) in self.share_of_a_bullet.iter_mut().enumerate() {
            if let Some(held) = &fighter_in(&self.game, seat).held {
                let settings = &self.game.brawl.anatomy.armory[held.weapon].settings;
                *share = if settings.is_gun { 1.0 / settings.start_bullets.max(1) as f32 } else { 0.0 };
            }
        }
    }

    fn promises(&self) -> Vec<f32> {
        (0..self.players).map(|seat| self.promise(seat)).collect()
    }

    pub fn promise(&self, seat: usize) -> f32 {
        self.settings.reward.guidance * self.eyes.routes.promise(&self.game, seat)
    }
}

pub fn no_aims(players: usize) -> Vec<Aims> {
    vec![Aims { toward: [[1.0, 0.0]; DIRECTIONS], has_reflexes: true }; players]
}

fn worth(own: &Outcome, gained: f32, settings: &RewardSettings) -> f32 {
    const FULL_HEALTH: f32 = 100.0;
    let RewardSettings { win, death, full_health_of_damage, block, .. } = *settings;
    f32::from(u8::from(own.has_won)) * win - own.deaths as f32 * death
        + gained / FULL_HEALTH * full_health_of_damage
        + own.blocks as f32 * block
}

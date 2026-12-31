use sf_characters::Input;
use sf_game::Game;

use crate::actions::Choice;
use crate::aim::Aims;
use crate::arena::{Arena, FRAMES_A_SECOND, no_aims};
use crate::eyes::Eyes;
use crate::head::{Fighter, Head};
use crate::outcome::fighter_in;
use crate::settings::Settings;

pub struct Pilots {
    heads: Vec<Head>,
    settings: Settings,
    seconds_per_decision: f32,
    seconds_until_the_next: f32,
    eyes: Eyes,
    choices: Vec<Choice>,
    aims: Vec<Aims>,
    random: fastrand::Rng,
}

impl Pilots {
    pub fn new(fighters: &[Fighter], seed: u64) -> Self {
        let mut known = fighters.iter().filter_map(Fighter::settings);
        let settings = known.next().unwrap_or_default();
        Self {
            heads: fighters.iter().map(Head::of).collect(),
            seconds_per_decision: settings.frames_per_decision as f32 / FRAMES_A_SECOND,
            settings,
            seconds_until_the_next: 0.0,
            eyes: Eyes::default(),
            choices: vec![Choice::default(); fighters.len()],
            aims: no_aims(fighters.len()),
            random: fastrand::Rng::with_seed(seed),
        }
    }

    fn is_time_to_decide(&mut self, seconds: f32) -> bool {
        const ALMOST: f32 = 1e-4;
        self.seconds_until_the_next -= seconds;
        let is_time = self.seconds_until_the_next < ALMOST;
        if is_time {
            self.seconds_until_the_next = (self.seconds_until_the_next + self.seconds_per_decision).max(0.0);
        }
        is_time
    }

    pub fn inputs(&mut self, game: &mut Game, seconds: f32) -> Vec<Input> {
        let is_first_frame = self.is_time_to_decide(seconds);
        if is_first_frame {
            let seats = 0..self.heads.len().min(game.controller_handler.players.len());
            self.decide(game, seats.map(|seat| (seat, seat)));
        }
        self.choices.iter().zip(&self.aims).map(|(choice, aims)| choice.input(aims, is_first_frame)).collect()
    }

    pub fn input_in(&mut self, seat: usize, game: &mut Game, seconds: f32) -> Input {
        let is_first_frame = self.is_time_to_decide(seconds);
        let players = game.controller_handler.players.len().max(seat + 1);
        self.choices.resize(players, Choice::default());
        self.aims.resize(players, no_aims(1)[0]);
        if is_first_frame {
            self.decide(game, std::iter::once((0, seat)));
        }
        self.choices[seat].input(&self.aims[seat], is_first_frame)
    }

    fn decide(&mut self, game: &mut Game, seats: impl Iterator<Item = (usize, usize)>) {
        self.eyes.note(game, &self.choices);
        self.choices.fill(Choice::default());
        let arena = Arena::around(game.clone(), &self.settings, self.eyes.clone(), self.random.u64(..));
        for (head, seat) in seats {
            if !fighter_in(game, seat).info.is_dead {
                (self.choices[seat], self.aims[seat]) = self.heads[head].choose(&arena, seat, &mut self.random);
            }
        }
    }
}

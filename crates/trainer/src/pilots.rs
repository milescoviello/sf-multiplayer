use sf_characters::Input;
use sf_game::Game;

use crate::actions::{Choice, Hands};
use crate::aim::Aims;
use crate::arena::{Arena, no_aims};
use crate::diary::Diary;
use crate::eyes::Eyes;
use crate::head::{Fighter, Head};
use crate::outcome::fighter_in;
use crate::settings::{FRAMES_A_SECOND, Settings};

pub struct Pilots {
    heads: Vec<Head>,
    settings: Settings,
    seconds_per_decision: f32,
    seconds_until_the_next: f32,
    seconds_per_frame: f32,
    eyes: Eyes,
    choices: Vec<Choice>,
    aims: Vec<Aims>,
    random: fastrand::Rng,
    pub diary: Option<Diary>,
}

impl Pilots {
    pub fn new(fighters: &[Fighter], seed: u64) -> Self {
        let mut known = fighters.iter().filter_map(Fighter::settings);
        let settings = known.next().unwrap_or_default();
        Self {
            heads: fighters.iter().map(Head::of).collect(),
            seconds_per_decision: settings.seconds_per_decision(),
            settings,
            seconds_until_the_next: 0.0,
            seconds_per_frame: 1.0 / FRAMES_A_SECOND,
            eyes: Eyes::default(),
            choices: vec![Choice::default(); fighters.len()],
            aims: no_aims(fighters.len()),
            random: fastrand::Rng::with_seed(seed),
            diary: None,
        }
    }

    fn is_time_to_decide(&mut self, seconds: f32) -> bool {
        const ALMOST: f32 = 1e-4;
        const OF_THE_LAST_FRAME: f32 = 0.05;
        self.seconds_per_frame += (seconds - self.seconds_per_frame) * OF_THE_LAST_FRAME;
        self.seconds_until_the_next -= seconds;
        let is_time = self.seconds_until_the_next < ALMOST;
        if is_time {
            self.seconds_until_the_next = (self.seconds_until_the_next + self.seconds_per_decision).max(0.0);
        }
        is_time
    }

    pub fn frames_a_second(&self) -> f32 {
        1.0 / self.seconds_per_frame
    }

    pub fn inputs(&mut self, game: &mut Game, seconds: f32) -> Vec<Input> {
        if let Some(diary) = &mut self.diary {
            diary.note_the_buttons(game);
        }
        let is_first_frame = self.is_time_to_decide(seconds);
        if is_first_frame {
            let seats = 0..self.heads.len().min(game.controller_handler.players.len());
            self.decide(game, seats.map(|seat| (seat, seat)));
        }
        let acts =
            self.choices.iter().zip(&self.aims).take(self.heads.len().min(game.controller_handler.players.len()));
        acts.enumerate()
            .map(|(seat, (choice, aims))| choice.input(aims, is_first_frame, Hands::of(game, seat)))
            .collect()
    }

    pub fn input_in(&mut self, seat: usize, game: &mut Game, seconds: f32) -> Input {
        let is_first_frame = self.is_time_to_decide(seconds);
        if is_first_frame || self.choices.len() <= seat {
            self.decide(game, std::iter::once((0, seat)));
        }
        self.choices[seat].input(&self.aims[seat], is_first_frame, Hands::of(game, seat))
    }

    fn decide(&mut self, game: &mut Game, seats: impl Iterator<Item = (usize, usize)>) {
        const FEWEST_SECONDS: f32 = 1.0 / 360.0;
        let seats: Vec<_> = seats.collect();
        let players = game.controller_handler.players.len().max(self.choices.len());
        self.choices.resize(players, Choice::default());
        self.aims.resize(players, no_aims(1)[0]);
        for seat in 0..game.controller_handler.players.len() {
            if seats.iter().all(|(_, own)| *own != seat) {
                self.choices[seat] = Choice::seen(game, seat, self.seconds_per_decision);
            }
        }
        self.eyes.note(game, &self.choices);
        self.choices.fill(Choice::default());
        let frames_a_second = 1.0 / self.seconds_per_frame.max(FEWEST_SECONDS);
        let arena =
            Arena::around(game.clone(), &self.settings, self.eyes.clone(), frames_a_second, self.random.u64(..));
        if let Some(diary) = &mut self.diary {
            diary.turn_the_page(&arena);
        }
        for (head, seat) in seats {
            if !fighter_in(game, seat).info.is_dead {
                (self.choices[seat], self.aims[seat]) = self.heads[head].choose(&arena, seat, &mut self.random);
            }
        }
    }
}

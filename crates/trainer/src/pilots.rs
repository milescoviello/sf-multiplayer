use sf_characters::Input;
use sf_game::Game;

use crate::actions::{Choice, Hands};
use crate::aim::Aims;
use crate::arena::{Arena, no_aims};
use crate::diary::Diary;
use crate::eyes::Eyes;
use crate::head::{Fighter, Head};
use crate::settings::{FRAMES_A_SECOND, Settings};
use crate::thinker::{Moment, Punctuality};
use crate::view::can_move;

pub struct Pilots {
    heads: Vec<Head>,
    settings: Settings,
    seconds_per_decision: f32,
    seconds_until_the_next: f32,
    seconds_per_frame: f32,
    eyes: Eyes,
    choices: Vec<Choice>,
    aims: Vec<Aims>,
    are_people: Vec<bool>,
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
            are_people: vec![],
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

    pub fn punctuality(&self) -> Punctuality {
        let all = self.heads.iter().map(Head::punctuality);
        all.fold(Punctuality::default(), |sum, own| Punctuality {
            in_time: sum.in_time + own.in_time,
            late: sum.late + own.late,
        })
    }

    pub fn frames_a_second(&self) -> f32 {
        1.0 / self.seconds_per_frame
    }

    pub fn inputs(&mut self, game: &mut Game, seconds: f32) -> Vec<Input> {
        if let Some(diary) = &mut self.diary {
            diary.note_the_buttons(game);
        }
        let is_first_frame = self.is_time_to_decide(seconds);
        let seats = 0..self.heads.len().min(game.controller_handler.players.len());
        if is_first_frame {
            self.decide(game, seats.clone().map(|seat| (seat, seat)));
        }
        seats.for_each(|seat| self.look_ahead(game, (seat, seat), is_first_frame));
        let acts =
            self.choices.iter().zip(&self.aims).take(self.heads.len().min(game.controller_handler.players.len()));
        acts.enumerate()
            .map(|(seat, (choice, aims))| {
                choice.input(aims, is_first_frame, Hands::of(game, seat, self.seconds_per_frame, (choice, aims)))
            })
            .collect()
    }

    pub fn input_in(&mut self, seat: usize, game: &mut Game, seconds: f32) -> Input {
        let is_first_frame = self.is_time_to_decide(seconds);
        if is_first_frame || self.choices.len() <= seat {
            self.decide(game, std::iter::once((0, seat)));
        }
        self.look_ahead(game, (0, seat), is_first_frame);
        let (choice, aims) = (&self.choices[seat], &self.aims[seat]);
        choice.input(aims, is_first_frame, Hands::of(game, seat, self.seconds_per_frame, (choice, aims)))
    }

    fn look_ahead(&mut self, game: &Game, (head, seat): (usize, usize), is_new: bool) {
        let frame = self.seconds_per_frame.max(f32::MIN_POSITIVE);
        let seconds = (self.seconds_until_the_next / frame).round().max(1.0) * frame;
        if !can_move(game, seat) || !self.heads[head].is_time_to_begin(seconds - frame) {
            return;
        }
        let arena = self.arena_around(game);
        let moment = Moment { is_new, ..arena.moment((&self.choices, &self.aims), seat, seconds) };
        self.heads[head].begin(moment, seat);
    }

    fn arena_around(&mut self, game: &Game) -> Arena {
        const FEWEST_SECONDS: f32 = 1.0 / 1000.0;
        let frames_a_second = 1.0 / self.seconds_per_frame.max(FEWEST_SECONDS);
        let seed = self.random.u64(..);
        let mut arena = Arena::around(game.clone(), &self.settings, self.eyes.clone(), frames_a_second, seed);
        let are_people = (0..arena.players).map(|seat| self.are_people.get(seat).copied().unwrap_or_default());
        arena.are_people = are_people.collect();
        arena
    }

    fn decide(&mut self, game: &mut Game, seats: impl Iterator<Item = (usize, usize)>) {
        let seats: Vec<_> = seats.collect();
        let players = game.controller_handler.players.len().max(self.choices.len());
        self.choices.resize(players, Choice::default());
        self.aims.resize(players, no_aims(1)[0]);
        let is_a_person = |seat: usize| seats.iter().all(|(_, own)| *own != seat);
        self.are_people = (0..game.controller_handler.players.len()).map(is_a_person).collect();
        for seat in 0..game.controller_handler.players.len() {
            if self.are_people[seat] {
                self.choices[seat] = Choice::seen(game, seat, self.seconds_per_decision, false);
            }
        }
        self.eyes.note(game, &self.choices);
        self.choices.fill(Choice::default());
        let arena = self.arena_around(game);
        if let Some(diary) = &mut self.diary {
            diary.turn_the_page(&arena);
        }
        for (head, seat) in seats {
            if can_move(game, seat) {
                (self.choices[seat], self.aims[seat]) = self.heads[head].choose(&arena, seat, &mut self.random);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use sf_game::invented::files;

    use super::Pilots;
    use crate::head::Fighter;
    use crate::starts::Starts;

    #[test]
    fn who_has_no_pilot_is_a_person() {
        let random = &mut fastrand::Rng::with_seed(3);
        let starts = Starts::new(&Arc::new(files()), &[(3, 1)], 1, random).expect("starts");
        let mut game = starts.choose(3, random).expect("a fight");
        let mut two = Pilots::new(&[Fighter::Sparring, Fighter::Sparring], 1);
        two.inputs(&mut game, 1.0 / 60.0);
        assert_eq!(two.arena_around(&game).are_people, [false, false, true]);
        let mut one = Pilots::new(&[Fighter::Sparring], 1);
        one.input_in(1, &mut game, 1.0 / 60.0);
        assert_eq!(one.arena_around(&game).are_people, [true, false, true]);
    }
}

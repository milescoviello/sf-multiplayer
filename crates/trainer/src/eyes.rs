use sf_game::Game;

use crate::actions::Choice;
use crate::aim::{Aims, aims};
use crate::routes::Routes;
use crate::rules::Rules;
use crate::sight::{self, Memory};
use crate::view::View;

#[derive(Clone, Default)]
pub struct Eyes {
    memory: Memory,
    view: Option<View>,
    seen_at: f64,
    pub routes: Routes,
}

impl Eyes {
    pub fn forget(&mut self, game: &mut Game) {
        *self = Self::default();
        self.memory.note(game);
        self.open(game);
    }

    pub fn note(&mut self, game: &mut Game, choices: &[Choice]) {
        self.memory.note(game);
        self.memory.note_the_choices(choices);
        self.open(game);
    }

    fn open(&mut self, game: &mut Game) {
        let mut view = View::of(game);
        if let Some(before) = &self.view {
            view.follow(before, (game.brawl.clock - self.seen_at) as f32);
        }
        self.seen_at = game.brawl.clock;
        self.routes.update(game, &view);
        self.view = Some(view);
    }

    pub fn view(&self) -> Option<&View> {
        self.view.as_ref()
    }

    pub fn last_choice(&self, seat: usize) -> Choice {
        self.memory.last_choice(seat)
    }

    pub fn shots_come_back_to(&self, seat: usize) -> bool {
        self.memory.shots_come_back_to(seat)
    }

    pub fn guess_the_choices_of_others(&mut self, game: &Game, seat: usize, seconds_per_decision: f32) {
        for other in (0..game.controller_handler.players.len()).filter(|other| *other != seat) {
            self.memory.guess(other, Choice::seen(game, other, seconds_per_decision, true));
        }
    }

    pub fn look(&self, game: &Game, rules: &Rules, seat: usize, out: &mut [f32]) -> Aims {
        if let Some(view) = &self.view {
            sight::write(game, (view, &self.routes.ways(game, seat)), &self.memory, rules, seat, out);
        }
        aims(game, seat)
    }
}

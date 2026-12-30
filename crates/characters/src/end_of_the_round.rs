use sf_stage::Stage;

use crate::Brawl;

#[derive(Clone, Copy, Debug, Default)]
pub struct EndOfTheRound {
    pub players_alive: usize,
    pub draws: usize,
}

impl Brawl {
    /// The game ends a round within the hit that decides it, and here the match hears of it after the step. So its numbers
    /// are set aside for it, and what else happens in the step draws the ones behind them.
    pub(crate) fn set_the_draws_of_the_end_aside(&mut self, stage: &mut Stage, dead: usize) {
        let end = &mut self.end_of_the_round;
        end.players_alive = end.players_alive.saturating_sub(1);
        if end.players_alive <= 1 {
            self.fighters[dead].random_at_its_death = Some(stage.random.clone());
            stage.random.skip(end.draws);
        }
    }
}

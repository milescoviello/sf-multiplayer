use Step::{CountsDown, Fights, Slows, Travels, Waits};

use crate::journey::NEW_MAP_COMES_AFTER;

const SLOWS_PER_SECOND: f32 = 3.0;
const SLOWEST: f32 = 0.01;
const TRAVEL_SECONDS: f32 = 2.1;
const STARTS_ALONE_AFTER: f32 = 3.5;
const COUNTDOWN_SECONDS: f32 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Step {
    Fights,
    Slows,
    Travels,
    Waits,
    CountsDown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cue {
    EnterMap,
    MapComes,
    BeReady,
    Fight,
}

#[derive(Clone, Copy, Debug)]
pub struct Round {
    step: Step,
    pace: f32,
    since: f32,
    is_called: bool,
    has_the_map: bool,
}

impl Default for Round {
    fn default() -> Self {
        Self { step: Fights, pace: 1.0, since: 0.0, is_called: false, has_the_map: false }
    }
}

impl Round {
    pub fn arrive(&mut self) {
        *self = Self { step: Slows, pace: 0.0, ..Self::default() };
    }

    pub fn leave_the_map(&mut self) {
        *self = Self { step: Slows, ..Self::default() };
    }

    pub fn call_to_fight(&mut self) {
        match self.step {
            Waits => self.go_on(CountsDown),
            Slows | Travels => self.is_called = true,
            CountsDown | Fights => {}
        }
    }

    pub fn is_fight_on(&self) -> bool {
        self.step == Fights
    }

    pub fn holds_everyone(&self) -> bool {
        self.step == Travels
    }

    pub fn travels_since(&self) -> Option<f32> {
        (self.step == Travels).then_some(self.since)
    }

    pub fn counts_down(&self) -> bool {
        self.step == CountsDown
    }

    pub fn waits_since(&self) -> Option<f32> {
        (self.step == Waits).then_some(self.since)
    }

    pub fn has_everyone_in_place(&self) -> bool {
        matches!(self.step, Waits | CountsDown | Fights)
    }

    pub fn pace(&self) -> f32 {
        match self.step {
            Fights | Slows | Travels => self.pace,
            Waits | CountsDown => 0.0,
        }
    }

    pub fn pass(&mut self, seconds: f32) -> Option<Cue> {
        self.since += seconds;
        match self.step {
            Slows => {
                self.pace -= self.pace * (seconds * SLOWS_PER_SECOND).min(1.0);
                if self.pace > SLOWEST {
                    return None;
                }
                self.go_on(Travels);
                (self.pace, self.has_the_map) = (1.0, false);
                Some(Cue::EnterMap)
            }
            Travels if !self.has_the_map && self.since >= NEW_MAP_COMES_AFTER => {
                self.has_the_map = true;
                Some(Cue::MapComes)
            }
            Travels if self.since >= TRAVEL_SECONDS => {
                self.go_on(if self.is_called { CountsDown } else { Waits });
                Some(Cue::BeReady)
            }
            Waits if self.since >= STARTS_ALONE_AFTER => {
                self.go_on(CountsDown);
                None
            }
            CountsDown if self.since >= COUNTDOWN_SECONDS => {
                *self = Self::default();
                Some(Cue::Fight)
            }
            _ => None,
        }
    }

    fn go_on(&mut self, step: Step) {
        (self.step, self.since) = (step, 0.0);
    }
}

#[cfg(test)]
mod tests {
    use super::{Cue, Round};

    const FRAME: f32 = 1.0 / 60.0;

    fn seconds_until(round: &mut Round, cue: Cue) -> f32 {
        let mut frames = 0.0;
        while round.pass(FRAME) != Some(cue) {
            frames += 1.0;
            assert!(frames < 600.0, "{cue:?} never came");
        }
        frames * FRAME
    }

    #[test]
    fn a_round_slows_travels_waits_for_the_call_and_counts_down() {
        let mut round = Round::default();
        round.leave_the_map();
        assert!(!round.is_fight_on() && round.pace() > 0.9);
        let slows = seconds_until(&mut round, Cue::EnterMap);
        assert!((1.4..1.6).contains(&slows), "it slowed down for {slows} s");
        assert!((seconds_until(&mut round, Cue::BeReady) - 2.1).abs() < 0.05);
        assert_eq!((round.pass(FRAME), round.pace(), round.is_fight_on()), (None, 0.0, false));
        round.call_to_fight();
        assert!((seconds_until(&mut round, Cue::Fight) - 1.0).abs() < 0.05);
        assert!(round.is_fight_on() && round.pace() >= 1.0);
        round.call_to_fight();
        assert_eq!(round.pass(FRAME), None);
    }

    #[test]
    fn an_early_call_counts_and_without_one_the_fight_starts_alone() {
        let mut early = Round::default();
        early.arrive();
        assert_eq!(early.pass(FRAME), Some(Cue::EnterMap));
        let mut late = early;
        early.call_to_fight();
        assert!((seconds_until(&mut early, Cue::Fight) - 3.1).abs() < 0.1);
        assert!((seconds_until(&mut late, Cue::Fight) - 6.6).abs() < 0.1);
    }
}

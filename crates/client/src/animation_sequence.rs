use sf_stage::{Coroutines, Yield};

use crate::real_time::RealTime;

const SECONDS_AFTER_THE_LAST: f32 = 0.3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Way {
    ToTheFirst,
    Open,
    Close,
}

#[derive(Clone, Copy, Debug)]
struct Playing {
    way: Way,
    played: usize,
    until: f32,
}

#[derive(Clone, Debug)]
pub struct AnimationSequence {
    pub is_playing: bool,
    pub selected_state: bool,
    pub current_state: bool,
    delay_before_playing_event: Vec<f32>,
    delay_before_playing_event_when_returning: Vec<f32>,
    coroutines: Coroutines<Playing>,
    realtime: RealTime,
}

impl AnimationSequence {
    pub fn new(delay_before_playing_event: Vec<f32>, delay_before_playing_event_when_returning: Vec<f32>) -> Self {
        Self {
            is_playing: false,
            selected_state: true,
            current_state: true,
            delay_before_playing_event,
            delay_before_playing_event_when_returning,
            coroutines: Coroutines::default(),
            realtime: RealTime::default(),
        }
    }

    pub fn begin_a_frame(&mut self, seconds: f32, realtime_seconds: f32) {
        self.realtime.pass(realtime_seconds);
        self.coroutines.begin_a_frame(seconds);
    }

    pub fn update(&mut self) {
        if self.selected_state != self.current_state && !self.is_playing {
            self.start(if self.selected_state { Way::Close } else { Way::Open });
        }
    }

    pub fn play(&mut self) {
        self.selected_state = !self.selected_state;
    }

    pub fn play_to(&mut self, state_to_set: bool) {
        self.selected_state = state_to_set;
    }

    pub fn play_animations(&mut self) {
        self.start(Way::ToTheFirst);
    }

    pub fn go_on(&mut self, state1_of_the_animations: &mut [bool]) {
        for own in self.coroutines.due_after_the_updates() {
            if self.realtime.since_startup() < own.until {
                self.coroutines.wait(Yield::Null, own);
            } else {
                self.play_the_next(own, state1_of_the_animations);
            }
        }
    }

    fn start(&mut self, way: Way) {
        self.is_playing = true;
        self.current_state = way == Way::Close;
        self.wait_for_the_next(way, 0);
    }

    fn wait_for_the_next(&mut self, way: Way, played: usize) {
        let delay = match way {
            Way::ToTheFirst | Way::Open => self.delay_before_playing_event.get(played),
            Way::Close => self.delay_before_playing_event_when_returning.iter().rev().nth(played),
        };
        let until = self.realtime.since_startup() + delay.copied().unwrap_or(SECONDS_AFTER_THE_LAST);
        self.coroutines.wait(Yield::Null, Playing { way, played, until });
    }

    fn play_the_next(&mut self, Playing { way, played, .. }: Playing, state1_of_the_animations: &mut [bool]) {
        let next = match way {
            Way::ToTheFirst | Way::Open => state1_of_the_animations.get_mut(played),
            Way::Close => state1_of_the_animations.iter_mut().rev().nth(played),
        };
        let Some(state1) = next else {
            self.is_playing = false;
            return;
        };
        *state1 = match way {
            Way::ToTheFirst => true,
            Way::Open => false,
            Way::Close => !*state1,
        };
        self.wait_for_the_next(way, played + 1);
    }
}

#[cfg(test)]
mod tests {
    use super::AnimationSequence;
    use crate::answers::{compare, list, yes};

    #[test]
    fn animations_play_one_after_the_other_as_in_the_game() {
        compare("AnimationSequence", |dice, answers| {
            dice.roll(1_000_000);
            let mut states = dice.some(0, 4, |dice, _| dice.chance());
            let mut delays = || states.iter().map(|_| dice.of(&[0.02, 0.1, 0.3])).collect();
            let mut own = AnimationSequence::new(delays(), delays());
            for _ in 0..60 {
                own.begin_a_frame(0.0, dice.of(&[1.0, 3.0, 9.0]) / 64.0);
                match dice.roll(12) {
                    0 | 1 => own.play(),
                    2 => own.play_to(dice.chance()),
                    3 => own.play_animations(),
                    _ => {}
                }
                own.update();
                own.go_on(&mut states);
                let own = [own.is_playing, own.selected_state, own.current_state].map(yes).join(" ");
                answers.say(format_args!("{own} {}", list(states.iter().map(|state| yes(*state)))));
            }
        });
    }
}

use sf_maps::{StateAnimation, StateCurve, evaluate};
use sf_physics::math::{Vec3, vec3};

use super::animation::{base_of, write};
use super::{LONGEST_FRAME, Script};
use crate::level::{Moment, State};
use crate::vector;

const SILENT_AT_FIRST_FOR_SECONDS: f32 = 1.0;
const COUNTER_AFTER_A_CHANGE: f32 = -3.0;
const COUNTER_AFTER_A_CHANGE_OF_THE_HOST: f32 = -2.0;
const ASIDE_WHEN_OFF: f32 = 2.0;

#[derive(Clone)]
pub struct Times {
    pub on_seconds: f32,
    pub off_seconds: f32,
    pub start_after: f32,
    pub start_on: bool,
}

#[derive(Clone)]
pub struct Ghost {
    times: Times,
    blink: Blink,
    is_on: bool,
    counter: f32,
    now: f64,
    next: Option<(f64, Change)>,
    home: Vec3,
}

#[derive(Clone, Copy)]
enum Change {
    BlinkOut,
    GoAside,
    TurnHollow,
    ComeBack,
}

impl Ghost {
    pub fn new(times: Times, motion: &StateAnimation, moment: &mut Moment) -> Self {
        let blink = Blink {
            motion: motion.clone(),
            base: base_of(moment, motion.animates),
            wants_first: times.start_on,
            is_first: times.start_on,
            silent_for: SILENT_AT_FIRST_FOR_SECONDS,
            age: None,
        };
        let home = vector(moment.own().position);
        let is_on = times.start_on;
        let made = Self { times, blink, is_on, counter: 0.0, now: 0.0, next: None, home };
        if !is_on {
            made.go(moment, ASIDE_WHEN_OFF);
            moment.switch_colliders(false);
            let end = evaluate(&motion.second.curve, 1.0);
            write(moment, motion.animates, motion.axes, made.blink.base, end);
        }
        made
    }

    fn wait(&mut self, seconds: f32, change: Change) {
        self.next = Some((self.now + f64::from(seconds), change));
    }

    fn fade_out(&mut self, counter: f32) {
        (self.is_on, self.counter) = (false, counter);
        self.wait(1.0, Change::BlinkOut);
    }

    fn fade_in(&mut self, counter: f32) {
        (self.is_on, self.counter) = (true, counter);
        self.blink.wants_first = true;
        self.wait(2.0, Change::ComeBack);
    }

    fn go(&self, moment: &mut Moment, aside: f32) {
        let mut to = moment.local();
        to.position = self.home + vec3(aside, 0.0, 0.0);
        moment.write(to);
    }
}

impl Script for Ghost {
    fn update(&mut self, moment: &mut Moment) {
        self.blink.update(moment);
        self.now += f64::from(moment.seconds);
        if self.times.start_after > 0.0 {
            self.times.start_after -= moment.seconds;
        } else {
            self.counter += moment.seconds;
            if !moment.is_guest && self.is_on && self.counter > self.times.on_seconds {
                self.fade_out(COUNTER_AFTER_A_CHANGE);
            }
            if !moment.is_guest && !self.is_on && self.counter > self.times.off_seconds {
                self.fade_in(COUNTER_AFTER_A_CHANGE);
            }
        }
    }

    fn after_the_updates(&mut self, moment: &mut Moment) {
        let Some((_, change)) = self.next.take_if(|(due, _)| *due <= self.now) else { return };
        match change {
            Change::BlinkOut => {
                self.blink.wants_first = false;
                self.wait(2.0, Change::GoAside);
            }
            Change::GoAside => {
                self.go(moment, ASIDE_WHEN_OFF);
                self.wait(0.1, Change::TurnHollow);
            }
            Change::TurnHollow => moment.switch_colliders(false),
            Change::ComeBack => {
                self.go(moment, 0.0);
                moment.switch_colliders(true);
            }
        }
    }

    fn state(&self) -> Option<State> {
        Some(State::Ghost { is_on: self.is_on })
    }

    fn follow_the_host(&mut self, state: State) {
        match state {
            State::Ghost { is_on: true } if !self.is_on => self.fade_in(COUNTER_AFTER_A_CHANGE_OF_THE_HOST),
            State::Ghost { is_on: false } if self.is_on => self.fade_out(COUNTER_AFTER_A_CHANGE_OF_THE_HOST),
            _ => {}
        }
    }

    fn end_of_frame(&mut self, moment: &mut Moment) {
        self.blink.go_on(moment);
    }
}

#[derive(Clone)]
struct Blink {
    motion: StateAnimation,
    base: Vec3,
    wants_first: bool,
    is_first: bool,
    silent_for: f32,
    age: Option<f32>,
}

impl Blink {
    fn update(&mut self, moment: &mut Moment) {
        if self.silent_for > 0.0 {
            self.silent_for -= moment.seconds;
        }
        if self.wants_first != self.is_first && self.age.is_none() {
            self.is_first = self.wants_first;
            if self.silent_for <= 0.0 {
                self.advance(0.0, moment);
            }
        }
    }

    fn go_on(&mut self, moment: &mut Moment) {
        let Some(age) = self.age else { return };
        if age < self.curve().duration {
            self.advance(age, moment);
        } else {
            self.age = None;
        }
    }

    fn curve(&self) -> &StateCurve {
        if self.is_first { &self.motion.first } else { &self.motion.second }
    }

    fn advance(&mut self, age: f32, moment: &mut Moment) {
        let age = age + moment.unscaled_seconds.clamp(0.0, LONGEST_FRAME);
        self.age = Some(age);
        let StateCurve { curve, duration, multiplier } = self.curve();
        let value = evaluate(curve, age / duration) * multiplier;
        write(moment, self.motion.animates, self.motion.axes, self.base, value);
    }
}

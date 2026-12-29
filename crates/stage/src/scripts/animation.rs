use sf_maps::{Animated, CallAction, CodeAnimation, evaluate};
use sf_physics::math::Vec3;

use super::Script;
use crate::level::{Moment, State};
use crate::vector;

/// The game keeps an object that shrinks to nothing at this size, because a scale of zero has no inverse.
const SMALLEST: f32 = 0.001;

#[derive(Clone)]
pub struct Animation {
    motion: CodeAnimation,
    base: Vec3,
    plays: Vec<Play>,
    loops_left: i32,
}

#[derive(Clone)]
struct Play {
    age: f32,
    waits: bool,
}

impl Animation {
    pub fn new(motion: &CodeAnimation, moment: &mut Moment) -> Self {
        let motion = CodeAnimation {
            duration: motion.duration * moment.stretch() + moment.draw([0.0, motion.random_duration]),
            ..motion.clone()
        };
        let base = base_of(moment, motion.animates);
        let mut made = Self { motion, base, plays: vec![], loops_left: 0 };
        made.enabled(moment);
        made
    }

    fn play(&mut self, moment: &mut Moment) {
        self.start(moment);
        self.loops_left = self.motion.loops;
    }

    fn start(&mut self, moment: &mut Moment) {
        if self.motion.first_delay > 0.0 {
            self.motion.first_delay -= moment.seconds;
            self.plays.push(Play { age: 0.0, waits: true });
        } else {
            self.advance(0.0, moment);
        }
    }

    fn finish(&mut self, moment: &mut Moment) {
        if self.loops_left > 0 {
            self.loops_left -= 1;
            self.start(moment);
        }
        if self.motion.looping {
            self.play(moment);
        }
        if self.motion.disables_object {
            moment.set_active(moment.node, false);
        }
        moment.asked.extend(self.motion.on_end.iter().cloned());
    }

    fn advance(&mut self, age: f32, moment: &mut Moment) {
        let age = age + if self.motion.in_real_time { moment.unscaled_seconds } else { moment.seconds };
        self.plays.push(Play { age, waits: false });
        let value = evaluate(&self.motion.curve, age / self.motion.duration) * self.motion.multiplier;
        let value = if self.motion.animates == Animated::Scale && value == 0.0 { SMALLEST } else { value };
        write(moment, self.motion.animates, self.motion.axes, self.base, value);
    }
}

impl Script for Animation {
    fn state(&self) -> Option<State> {
        self.motion.synced.then_some(State::Animation { seconds: self.motion.duration })
    }

    fn follow_the_host(&mut self, state: State) {
        if let State::Animation { seconds } = state {
            self.motion.duration = seconds;
        }
    }

    fn after_the_updates(&mut self, moment: &mut Moment) {
        for play in std::mem::take(&mut self.plays) {
            if !play.waits {
                self.plays.push(play);
            } else if self.motion.first_delay > 0.0 {
                self.motion.first_delay -= moment.seconds;
                self.plays.push(play);
            } else {
                self.advance(0.0, moment);
            }
        }
    }

    fn enabled(&mut self, moment: &mut Moment) {
        if self.motion.play_on_awake {
            self.start(moment);
        }
    }

    fn disabled(&mut self, moment: &mut Moment) {
        self.plays.clear();
        let mut to = moment.local();
        match self.motion.animates {
            Animated::Position => to.position = self.base,
            Animated::Scale => to.scale = self.base,
        }
        moment.write(to);
    }

    fn end_of_frame(&mut self, moment: &mut Moment) {
        for play in std::mem::take(&mut self.plays) {
            if play.waits {
                self.plays.push(play);
            } else if play.age < self.motion.duration {
                self.advance(play.age, moment);
            } else {
                self.finish(moment);
            }
        }
    }

    fn called(&mut self, action: CallAction, moment: &mut Moment) {
        if matches!(action, CallAction::RockGo | CallAction::PlayAnimation) {
            self.play(moment);
        }
    }
}

pub fn base_of(moment: &Moment, animated: Animated) -> Vec3 {
    let own = moment.own();
    vector(if animated == Animated::Position { own.position } else { own.scale })
}

pub fn write(moment: &mut Moment, animated: Animated, axes: [bool; 3], base: Vec3, value: f32) {
    let mut to = moment.local();
    let (target, change): (&mut Vec3, fn(f32, f32) -> f32) = match animated {
        Animated::Position => (&mut to.position, |value, base| value + base),
        Animated::Scale => (&mut to.scale, |value, base| value * base),
    };
    let part = |is_on: bool, now: f32, base: f32| if is_on { change(value, base) } else { now };
    target.x = part(axes[0], target.x, base.x);
    target.y = part(axes[1], target.y, base.y);
    target.z = part(axes[2], target.z, base.z);
    moment.write(to);
}

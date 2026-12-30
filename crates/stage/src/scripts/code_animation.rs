use sf_maps::{Animated, CallAction, evaluate};
use sf_physics::math::Vec3;

use super::Script;
use super::animation_target::{AnimationTarget, Property, animated_by, set_axes};
use super::coroutines::{Coroutines, Yield};
use crate::level::{Frame, Moment, State};

#[derive(Clone, Debug)]
pub struct CodeAnimation {
    own: sf_maps::CodeAnimation,
    base: Vec3,
    current_loops: i32,
    coroutines: Coroutines<Animation>,
}

#[derive(Clone, Copy, Debug)]
enum Animation {
    Starts,
    Plays { t: f32 },
}

impl CodeAnimation {
    pub fn awake(
        own: &sf_maps::CodeAnimation,
        [stretch, added_duration]: [f32; 2],
        target: &mut impl AnimationTarget,
    ) -> Self {
        let mut own = own.clone();
        own.duration *= stretch;
        own.duration += added_duration;
        let base = target.get(property(own.animates));
        Self { own, base, current_loops: 0, coroutines: Coroutines::default() }
    }

    pub fn awake_again(&mut self, draw: impl FnOnce([f32; 2]) -> f32, target: &mut impl AnimationTarget) {
        self.own.duration += draw([0.0, self.own.random_duration]);
        self.base = target.get(property(self.own.animates));
    }

    pub fn on_enable(&mut self, frame: Frame, target: &mut impl AnimationTarget) {
        if self.own.play_on_awake {
            self.animation(Animation::Starts, frame, target);
        }
    }

    pub fn play(&mut self, frame: Frame, target: &mut impl AnimationTarget) {
        self.animation(Animation::Starts, frame, target);
        self.current_loops = self.own.loops;
    }

    pub fn is_playing(&self) -> bool {
        !self.coroutines.is_empty()
    }

    pub fn after_the_updates(&mut self, frame: Frame, target: &mut impl AnimationTarget) {
        for state in self.coroutines.due_after_the_updates() {
            self.animation(state, frame, target);
        }
    }

    pub fn end_of_frame(&mut self, frame: Frame, target: &mut impl AnimationTarget) {
        for state in self.coroutines.due_at_the_end_of_the_frame() {
            self.animation(state, frame, target);
        }
    }

    fn animation(&mut self, state: Animation, frame: Frame, target: &mut impl AnimationTarget) {
        let mut t = match state {
            Animation::Starts if self.own.first_delay > 0.0 => {
                self.own.first_delay -= frame.seconds;
                return self.coroutines.wait(Yield::Null, Animation::Starts);
            }
            Animation::Starts => 0.0,
            Animation::Plays { t } => t,
        };
        if t < self.own.duration {
            t += if self.own.in_real_time { frame.unscaled_seconds } else { frame.seconds };
            let mut curve_value = evaluate(&self.own.curve, t / self.own.duration) * self.own.multiplier;
            if self.own.animates == Animated::Scale && curve_value == 0.0 {
                curve_value = 0.001;
            }
            let to = animated_by(curve_value, self.base, self.own.animates);
            set_axes(target, property(self.own.animates), self.own.axes, to);
            return self.coroutines.wait(Yield::WaitForEndOfFrame, Animation::Plays { t });
        }
        if self.current_loops > 0 {
            self.current_loops -= 1;
            self.animation(Animation::Starts, frame, target);
        }
        if self.own.looping {
            self.play(frame, target);
        }
        if self.own.disables_object {
            target.set_active(false);
        }
        target.invoke(&self.own.on_end);
    }

    pub fn on_disable(&mut self, target: &mut impl AnimationTarget) {
        self.coroutines.stop_all();
        target.set(property(self.own.animates), self.base);
    }
}

fn property(animation_type: Animated) -> Property {
    match animation_type {
        Animated::Scale => Property::LocalScale,
        Animated::Position => Property::LocalPosition,
    }
}

impl Script for CodeAnimation {
    fn on_enable(&mut self, moment: &mut Moment) {
        self.on_enable(moment.frame(), moment);
    }

    fn on_disable(&mut self, moment: &mut Moment) {
        self.on_disable(moment);
    }

    fn after_the_updates(&mut self, moment: &mut Moment) {
        self.after_the_updates(moment.frame(), moment);
    }

    fn end_of_frame(&mut self, moment: &mut Moment) {
        self.end_of_frame(moment.frame(), moment);
    }

    fn waits_for_the_end_of_the_frame(&self) -> bool {
        self.coroutines.wait_for_the_end_of_the_frame()
    }

    fn called(&mut self, action: CallAction, moment: &mut Moment) {
        if matches!(action, CallAction::RockGo | CallAction::PlayAnimation) {
            self.play(moment.frame(), moment);
        }
    }

    fn get_data(&self) -> Option<State> {
        self.own.synced.then_some(State::Animation { seconds: self.own.duration })
    }

    fn set_data(&mut self, state: State, _: &mut Moment) {
        if let State::Animation { seconds } = state {
            self.own.duration = seconds;
        }
    }
}

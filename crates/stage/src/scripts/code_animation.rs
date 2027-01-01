use sf_maps::{AnimationType, CallAction, evaluate};
use sf_physics::math::Vec3;

use super::Script;
use super::animation_target::{AnimationTarget, Property, animated_by, set_axes};
use super::coroutines::{Coroutines, Yield};
use crate::level::{Frame, State};
use crate::moment::Moment;

#[derive(Clone, Debug)]
pub struct CodeAnimation {
    own: sf_maps::CodeAnimation,
    base: Vec3,
    current_loops: i32,
    is_playing: bool,
    was_stopped: bool,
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
        stretched_and_added: [f32; 2],
        target: &mut impl AnimationTarget,
    ) -> Self {
        let coroutines = Coroutines::default();
        let (own, base) = (own.clone(), Vec3::ZERO);
        let mut made = Self { own, base, current_loops: 0, is_playing: false, was_stopped: false, coroutines };
        made.awake_again(stretched_and_added, target);
        made
    }

    pub fn awake_again(&mut self, [stretch, added_duration]: [f32; 2], target: &mut impl AnimationTarget) {
        self.own.duration *= stretch;
        self.own.duration += added_duration;
        self.base = target.get(property(self.own.animates));
    }

    pub fn recieve_map_info(&mut self, duration: f32) {
        self.own.duration = duration;
    }

    pub fn random_duration(&self) -> f32 {
        self.own.random_duration
    }

    pub fn duration(&self) -> f32 {
        self.own.duration
    }

    pub fn first_delay(&self) -> f32 {
        self.own.first_delay
    }

    pub fn current_loops(&self) -> i32 {
        self.current_loops
    }

    pub fn on_enable(&mut self, frame: Frame, target: &mut impl AnimationTarget) {
        if self.own.play_on_awake {
            self.animation(Animation::Starts, frame, target);
        }
    }

    pub fn play(&mut self, frame: Frame, target: &mut impl AnimationTarget, is_active: bool) {
        if is_active {
            self.animation(Animation::Starts, frame, target);
        }
        self.current_loops = self.own.loops;
    }

    pub fn is_playing(&self) -> bool {
        self.is_playing
    }

    pub fn begin_a_frame(&mut self, seconds: f32) {
        self.coroutines.begin_a_frame(seconds);
    }

    pub fn after_the_updates(&mut self, frame: Frame, target: &mut impl AnimationTarget) {
        let due = self.coroutines.due_after_the_updates();
        self.go_on(due, frame, target);
    }

    pub fn end_of_frame(&mut self, frame: Frame, target: &mut impl AnimationTarget) {
        let due = self.coroutines.due_at_the_end_of_the_frame();
        self.go_on(due, frame, target);
    }

    fn go_on(&mut self, due: Vec<Animation>, frame: Frame, target: &mut impl AnimationTarget) {
        self.was_stopped = false;
        for state in due {
            if !self.was_stopped {
                self.animation(state, frame, target);
            }
        }
    }

    fn animation(&mut self, state: Animation, frame: Frame, target: &mut impl AnimationTarget) {
        if matches!(state, Animation::Starts) {
            self.is_playing = true;
        }
        let mut t = match state {
            Animation::Starts if self.own.first_delay > 0.0 => {
                self.own.first_delay -= frame.seconds;
                return self.coroutines.wait(Yield::Null, Animation::Starts);
            }
            Animation::Starts => 0.0,
            Animation::Plays { t } => t,
        };
        if t < self.own.duration {
            let ignores_the_time_scale = self.own.in_real_time && frame.pause_time > 0.0;
            t += if ignores_the_time_scale { frame.unscaled_seconds } else { frame.seconds };
            let mut curve_value = evaluate(&self.own.curve, t / self.own.duration) * self.own.multiplier;
            if self.own.animates == AnimationType::Scale && curve_value == 0.0 {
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
            self.play(frame, target, true);
        }
        if self.own.disables_object {
            target.set_active(false);
            self.on_disable(target);
        }
        target.invoke(&self.own.on_end);
        self.is_playing = false;
    }

    pub fn on_disable(&mut self, target: &mut impl AnimationTarget) {
        self.coroutines.stop_all();
        (self.is_playing, self.was_stopped) = (false, true);
        target.set(property(self.own.animates), self.base);
    }
}

fn property(animation_type: AnimationType) -> Property {
    match animation_type {
        AnimationType::Scale => Property::LocalScale,
        AnimationType::Position => Property::LocalPosition,
    }
}

impl Script for CodeAnimation {
    fn begin_a_frame(&mut self, seconds: f32) {
        self.begin_a_frame(seconds);
    }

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
            let can_wait = moment.is_active();
            self.play(moment.frame(), moment, can_wait);
        } else if action == CallAction::StopAnimations {
            self.coroutines.stop_all();
        }
    }

    fn get_data(&self) -> Option<State> {
        self.own.synced.then_some(State::Animation { seconds: self.own.duration })
    }

    fn set_data(&mut self, state: State, _: &mut Moment) {
        if let State::Animation { seconds } = state {
            self.recieve_map_info(seconds);
        }
    }
}

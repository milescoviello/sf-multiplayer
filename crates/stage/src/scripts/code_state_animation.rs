use sf_maps::{AnimationType, CallAction, StateAnimation, StateCurve, evaluate};
use sf_physics::math::Vec3;

use super::animation_target::{AnimationTarget, Property, animated_by, set_axes};
use super::coroutines::{Coroutines, Yield};
use super::{LONGEST_FRAME, Script};
use crate::level::Frame;
use crate::moment::Moment;

#[derive(Clone)]
pub struct CodeStateAnimation {
    pub state1: bool,
    pub dont_play_for: f32,
    own: StateAnimation,
    property: Property,
    base: Vec3,
    is_state1: bool,
    is_animating: bool,
    coroutines: Coroutines<Animation>,
}

#[derive(Clone, Copy)]
struct Animation {
    is_first: bool,
    t: f32,
}

impl CodeStateAnimation {
    pub fn start(own: &StateAnimation, target: &mut impl AnimationTarget) -> Self {
        let property = match own.animates {
            AnimationType::Position if target.has_rect_transform() => Property::AnchoredPosition,
            AnimationType::Position => Property::LocalPosition,
            AnimationType::Scale if target.has_rect_transform() && own.rect_scale => Property::SizeDelta,
            AnimationType::Scale => Property::LocalScale,
        };
        let base = target.get(property);
        let mut made = Self {
            state1: own.starts_in_first,
            dont_play_for: own.dont_play_for,
            own: own.clone(),
            property,
            base,
            is_state1: true,
            is_animating: false,
            coroutines: Coroutines::default(),
        };
        if !made.state1 {
            made.show_state2(target);
        }
        made
    }

    fn show_state2(&mut self, target: &mut impl AnimationTarget) {
        let end = evaluate(&self.own.second.curve, 1.0);
        match self.property {
            Property::LocalPosition => return,
            Property::AnchoredPosition => {
                let end = end * self.own.second.multiplier;
                set_axes(target, self.property, self.own.axes, |_| end);
            }
            Property::LocalScale | Property::SizeDelta => {
                set_axes(target, self.property, self.own.axes, animated_by(end, self.base, AnimationType::Scale));
            }
        }
        if self.property == Property::SizeDelta {
            target.set(self.property, target.get(self.property) * self.own.first.multiplier);
        }
        self.is_state1 = false;
    }

    pub fn is_animating(&self) -> bool {
        self.is_animating
    }

    pub fn is_state1(&self) -> bool {
        self.is_state1
    }

    pub fn switch(&mut self) {
        self.state1 = !self.state1;
    }

    pub fn update(&mut self, frame: Frame, target: &mut impl AnimationTarget) {
        if self.dont_play_for > 0.0 {
            self.dont_play_for -= frame.seconds;
        }
        for is_first in [true, false] {
            if self.state1 == is_first && self.is_state1 != is_first && !self.is_animating {
                if self.dont_play_for <= 0.0 {
                    self.animation(Animation { is_first, t: 0.0 }, frame, target);
                }
                self.is_state1 = is_first;
            }
        }
    }

    pub fn end_of_frame(&mut self, frame: Frame, target: &mut impl AnimationTarget) {
        for state in self.coroutines.due_at_the_end_of_the_frame() {
            self.animation(state, frame, target);
        }
    }

    fn animation(&mut self, state: Animation, frame: Frame, target: &mut impl AnimationTarget) {
        let Animation { is_first, mut t } = state;
        let StateCurve { curve, duration, multiplier } = if is_first { &self.own.first } else { &self.own.second };
        self.is_animating = t < *duration;
        if self.is_animating {
            let seconds = if self.own.scale_with_time_scale { frame.seconds } else { frame.unscaled_seconds };
            t += seconds.clamp(0.0, LONGEST_FRAME);
            let curve_value = evaluate(curve, t / duration) * multiplier;
            let to = animated_by(curve_value, self.base, self.own.animates);
            set_axes(target, self.property, self.own.axes, to);
            self.coroutines.wait(Yield::WaitForEndOfFrame, Animation { is_first, t });
        }
    }

    pub fn stop_all_coroutines(&mut self) {
        self.coroutines.stop_all();
    }
}

impl Script for CodeStateAnimation {
    fn update(&mut self, moment: &mut Moment) {
        self.update(moment.frame(), moment);
    }

    fn end_of_frame(&mut self, moment: &mut Moment) {
        self.end_of_frame(moment.frame(), moment);
    }

    fn waits_for_the_end_of_the_frame(&self) -> bool {
        self.coroutines.wait_for_the_end_of_the_frame()
    }

    fn on_disable(&mut self, _: &mut Moment) {
        self.stop_all_coroutines();
    }

    fn called(&mut self, action: CallAction, _: &mut Moment) {
        if action == CallAction::SwitchState {
            self.switch();
        }
    }

    fn set_state1(&mut self, on: bool) {
        self.state1 = on;
    }
}

use sf_maps::{Animated, Call, Curve, Key, StateAnimation, StateCurve};
use sf_physics::math::{Vec3, vec3};
use sf_stage::{AnimationTarget, CodeStateAnimation, Frame, Property};

#[derive(Default)]
struct Label {
    anchored_position: Vec3,
    size_delta: Vec3,
}

impl AnimationTarget for Label {
    fn has_rect_transform(&self) -> bool {
        true
    }

    fn get(&self, property: Property) -> Vec3 {
        if property == Property::SizeDelta { self.size_delta } else { self.anchored_position }
    }

    fn set(&mut self, property: Property, to: Vec3) {
        *(if property == Property::SizeDelta { &mut self.size_delta } else { &mut self.anchored_position }) = to;
    }

    fn set_active(&mut self, _: bool) {}

    fn invoke(&mut self, _: &[Call]) {}

    fn random_value(&mut self) -> f32 {
        1.0
    }

    fn random_range(&mut self, [least, _]: [f32; 2]) -> f32 {
        least
    }
}

fn switch(animates: Animated, starts_in_first: bool) -> StateAnimation {
    let line = |from: f32, to: f32| {
        let key = |time, value| Key { time, value, slope_in: to - from, slope_out: to - from };
        Curve { keys: vec![key(0.0, from), key(1.0, to)] }
    };
    StateAnimation {
        animates,
        starts_in_first,
        rect_scale: true,
        scale_with_time_scale: false,
        dont_play_for: 0.0,
        axes: [true, false, true],
        first: StateCurve { curve: line(0.0, 1.0), duration: 0.04, multiplier: 3.0 },
        second: StateCurve { curve: line(1.0, 0.5), duration: 0.04, multiplier: 2.0 },
    }
}

#[test]
fn a_frame_that_starts_in_its_second_state_takes_the_multiplier_of_the_first() {
    let mut label = Label { size_delta: vec3(100.0, 40.0, 7.0), ..Label::default() };
    let _ = CodeStateAnimation::start(&switch(Animated::Scale, false), &mut label);
    assert_eq!(label.size_delta, vec3(150.0, 120.0, 21.0));
}

#[test]
fn an_anchored_position_moves_twice_in_the_frame_in_which_it_is_switched() {
    let mut label = Label { anchored_position: vec3(10.0, 20.0, 0.0), ..Label::default() };
    let mut animation = CodeStateAnimation::start(&switch(Animated::Position, true), &mut label);
    let frame = Frame::of(0.01);
    let mut seen = vec![];
    for at in 0..5 {
        if at == 1 {
            animation.switch();
        }
        animation.update(frame, &mut label);
        animation.end_of_frame(frame, &mut label);
        seen.push(label.anchored_position.x);
    }
    let near = |a: f32, b: f32| (a - b).abs() < 1e-4;
    assert!(seen.iter().zip([10.0, 11.5, 11.25, 11.0, 11.0]).all(|(seen, wanted)| near(*seen, wanted)), "{seen:?}");
    assert_eq!(label.anchored_position.y, 20.0);
}

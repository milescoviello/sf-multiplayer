use sf_maps::{Animated, Call, Curve, Key, StateAnimation, StateCurve, UnityRandom};
use sf_physics::math::{Vec3, vec3};
use sf_stage::{AnimationTarget, CodeAnimation, CodeStateAnimation, Frame, Property};

use crate::dice::Dice;
use crate::level_selection::start;
use crate::{Answers, compare, hex, yes};

struct Place {
    position: Vec3,
    scale: Vec3,
    size: Vec3,
    is_on: bool,
    is_the_parent_on: bool,
    ends: usize,
}

impl Place {
    fn is_active(&self) -> bool {
        self.is_on && self.is_the_parent_on
    }
}

impl AnimationTarget for Place {
    fn has_rect_transform(&self) -> bool {
        true
    }

    fn get(&self, property: Property) -> Vec3 {
        match property {
            Property::LocalPosition => self.position,
            Property::AnchoredPosition => vec3(self.position.x, self.position.y, 0.0),
            Property::LocalScale => self.scale,
            Property::SizeDelta => self.size,
        }
    }

    fn set(&mut self, property: Property, to: Vec3) {
        match property {
            Property::LocalPosition => self.position = to,
            Property::AnchoredPosition => (self.position.x, self.position.y) = (to.x, to.y),
            Property::LocalScale => self.scale = to,
            Property::SizeDelta => self.size = to,
        }
    }

    fn set_active(&mut self, on: bool) {
        self.is_on = on;
    }

    fn invoke(&mut self, _: &[Call]) {
        self.ends += 1;
    }
}

pub fn curve(dice: &mut Dice) -> Curve {
    let pauses = dice.some(1, 3, |dice, _| dice.of(&[0.25, 0.5]));
    let mut time = 0.0;
    let mut times = vec![0.0];
    for pause in pauses {
        time += pause;
        times.push(time);
    }
    let (slope_in, slope_out) = (f32::INFINITY, f32::INFINITY);
    let value = |dice: &mut Dice| dice.of(&[-2.0, -0.5, 0.0, 0.3, 1.0, 1.7]);
    Curve { keys: times.into_iter().map(|time| Key { time, value: value(dice), slope_in, slope_out }).collect() }
}

fn place(dice: &mut Dice) -> (UnityRandom, &'static str, Place) {
    let random = start(dice);
    let name = dice.of(&["a", "moving", "platform"]);
    let mut roll = |parts: f32| dice.roll(9) as f32 / parts;
    let position = vec3(roll(1.0) - 4.0, roll(3.0), roll(7.0));
    let size = vec3(roll(1.0), roll(3.0), 0.0);
    let scale = vec3(dice.of(&[1.0, 0.7]), dice.of(&[1.0, 1.3]), dice.of(&[1.0, 0.1]));
    (random, name, Place { position, scale, size, is_on: true, is_the_parent_on: true, ends: 0 })
}

fn frame(dice: &mut Dice) -> Frame {
    let seconds = dice.of(&[1.0, 2.0, 3.0]) / 64.0;
    Frame { seconds, unscaled_seconds: dice.of(&[1.0, 2.0, 20.0]) / 64.0, pause_time: 1.0 }
}

fn tell(answers: &mut Answers, place: &mut Place) {
    (0..std::mem::take(&mut place.ends)).for_each(|_| answers.say("ends"));
    let Place { position, scale, size, .. } = place;
    let parts = [position.x, position.y, position.z, scale.x, scale.y, scale.z, size.x, size.y];
    answers.say(parts.map(|part| format!("{:08x}", part.to_bits())).join(" "));
}

struct Moving {
    settings: sf_maps::CodeAnimation,
    made: Option<CodeAnimation>,
    name: &'static str,
    stretch: f32,
    is_told: bool,
    is_awake: bool,
}

impl Moving {
    fn new(name: &'static str, is_awake: bool, dice: &mut Dice) -> Self {
        let hosts = dice.chance();
        let is_online = dice.one_in(3);
        let animates = dice.of(&[Animated::Scale, Animated::Position]);
        let (looping, play_on_awake) = (dice.one_in(4), dice.chance());
        let (disables_object, in_real_time) = (dice.one_in(4), dice.chance());
        let axes = [(); 3].map(|()| dice.chance());
        let settings = sf_maps::CodeAnimation {
            animates,
            looping,
            play_on_awake,
            disables_object,
            in_real_time,
            axes,
            curve: curve(dice),
            duration: dice.of(&[if looping { 0.05 } else { 0.0 }, 0.05, 0.1, 0.3]),
            random_duration: dice.of(&[0.0, 0.0, 0.2]),
            multiplier: dice.of(&[1.0, 1.0, -0.7]),
            first_delay: dice.of(&[0.0, 0.0, 0.05]),
            loops: dice.roll(3) as i32,
            on_end: vec![],
            synced: dice.chance(),
        };
        let is_told = settings.synced && is_online && hosts;
        let stretch = if dice.one_in(4) { dice.of(&[0.8, 1.1]) } else { 1.0 };
        Self { settings, made: None, name, stretch, is_told, is_awake }
    }

    fn awake(&mut self, random: &mut UnityRandom, place: &mut Place, answers: &mut Answers) {
        let drawn = [self.stretch, random.between(0.0, self.settings.random_duration)];
        match &mut self.made {
            Some(made) => made.awake_again(drawn, place),
            None => self.made = Some(CodeAnimation::awake(&self.settings, drawn, place)),
        }
        if self.is_told {
            let duration = self.made.as_ref().map_or(0.0, CodeAnimation::duration);
            answers.say(format_args!("tells {}", hex(&sf_stage::map_info_of_an_animation(self.name.len(), duration))));
        }
    }

    fn tell(&self, place: &Place, answers: &mut Answers) {
        let sf_maps::CodeAnimation { duration, first_delay, .. } = self.settings;
        let known = self.made.as_ref();
        let times = known.map_or([duration, first_delay], |made| [made.duration(), made.first_delay()]);
        let [duration, first_delay] = times.map(f32::to_bits);
        let (is_playing, loops) = known.map_or((false, 0), |made| (made.is_playing(), made.current_loops()));
        answers.say(format_args!("{duration:08x} {first_delay:08x} {} {loops} {}", yes(is_playing), yes(place.is_on)));
    }
}

#[test]
fn an_animation_plays_as_in_the_game() {
    compare("CodeAnimation", |dice, answers| {
        let is_awake = !dice.one_in(4);
        let (mut random, name, mut place) = place(dice);
        let mut own = Moving::new(name, is_awake, dice);
        place.is_on = own.is_awake;
        if own.is_awake {
            own.awake(&mut random, &mut place, answers);
            own.made.iter_mut().for_each(|made| made.on_enable(Frame::of(0.0), &mut place));
        }
        for _ in 0..40 {
            let frame = frame(dice);
            let frame = Frame { pause_time: dice.of(&[0.0, 1.0, 1.0]), ..frame };
            let was_active = place.is_active();
            own.made.iter_mut().for_each(|made| made.begin_a_frame(frame.seconds));
            match dice.roll(8) {
                0 => {
                    if own.made.is_none() {
                        own.awake(&mut random, &mut place, answers);
                    }
                    own.made.iter_mut().for_each(|made| made.play(frame, &mut place, was_active));
                }
                1 => {
                    if !own.is_awake && place.is_the_parent_on && !place.is_on {
                        own.is_awake = true;
                        own.awake(&mut random, &mut place, answers);
                    }
                    place.is_on ^= own.is_awake;
                }
                2 => place.is_the_parent_on ^= own.is_awake,
                3 => {
                    let is_meant = dice.of(&[name.len(), 5]) == name.len();
                    let duration = dice.of(&[0.02, 0.2]);
                    match &mut own.made {
                        Some(made) if is_meant => made.recieve_map_info(duration),
                        None if is_meant => own.settings.duration = duration,
                        _ => {}
                    }
                }
                _ => {}
            }
            if let Some(made) = &mut own.made {
                match (was_active, place.is_active()) {
                    (true, false) => made.on_disable(&mut place),
                    (false, true) => made.on_enable(frame, &mut place),
                    _ => {}
                }
                made.after_the_updates(frame, &mut place);
                made.end_of_frame(frame, &mut place);
            }
            tell(answers, &mut place);
            own.tell(&place, answers);
        }
    });
}

#[test]
fn a_state_animation_switches_as_in_the_game() {
    compare("CodeStateAnimation", |dice, answers| {
        let (_, _, mut place) = place(dice);
        let animates = dice.of(&[Animated::Scale, Animated::Position]);
        let (starts_in_first, rect_scale, scale_with_time_scale) = (dice.chance(), dice.chance(), dice.chance());
        let axes = [(); 3].map(|()| dice.chance());
        let state = |dice: &mut Dice, last: f32| StateCurve {
            curve: curve(dice),
            duration: dice.of(&[0.0, 0.05, 0.1]),
            multiplier: dice.of(&[1.0, 1.0, last]),
        };
        let (first, second) = (state(dice, -0.7), state(dice, 3.0));
        let dont_play_for = dice.of(&[0.0, 0.0, 0.05]);
        let settings = StateAnimation {
            animates,
            starts_in_first,
            rect_scale,
            scale_with_time_scale,
            dont_play_for,
            axes,
            first,
            second,
        };
        let mut own = CodeStateAnimation::start(&settings, &mut place);
        for _ in 0..40 {
            let frame = frame(dice);
            match dice.roll(8) {
                0 => own.switch(),
                1 => own.state1 = dice.chance(),
                2 => {
                    place.is_the_parent_on ^= true;
                    if !place.is_active() {
                        own.stop_all_coroutines();
                    }
                }
                3 => own.dont_play_for = dice.of(&[0.0, 0.05]),
                _ => {}
            }
            if place.is_active() {
                own.update(frame, &mut place);
            }
            own.end_of_frame(frame, &mut place);
            tell(answers, &mut place);
            let flags = [own.state1, own.is_animating(), own.is_state1()].map(yes).join(" ");
            answers.say(format_args!("{flags} {:08x}", own.dont_play_for.to_bits()));
        }
    });
}

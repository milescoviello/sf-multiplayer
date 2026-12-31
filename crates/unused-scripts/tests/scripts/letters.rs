use sf_maps::{Curve, Key};
use sf_unused_scripts::text_examples::engine::Wait;
use sf_unused_scripts::text_examples::label::Label;
use sf_unused_scripts::text_examples::skew_text_example::SkewTextExample;
use sf_unused_scripts::text_examples::vertex_color_cycler::VertexColorCycler;
use sf_unused_scripts::text_examples::vertex_jitter::VertexJitter;
use sf_unused_scripts::text_examples::vertex_shake_a::VertexShakeA;
use sf_unused_scripts::text_examples::vertex_shake_b::VertexShakeB;
use sf_unused_scripts::text_examples::vertex_zoom::VertexZoom;
use sf_unused_scripts::text_examples::warp_text_example::WarpTextExample;

use crate::answers::compare;
use crate::dice::Dice;
use crate::library::{Library, Stage, a_label, lay_out, tell_the_shapes, tell_the_wait};

fn much(dice: &mut Dice) -> f32 {
    dice.of(&[1.0, 0.0, 2.5, -0.3])
}

trait Bends: Default {
    fn choose(&mut self, dice: &mut Dice);
    fn enable(&mut self, _on: bool) {}
    fn hear(&mut self, _is_its_own: bool) {}
    fn start(&mut self, label: &mut Label, dice: &mut Dice, stage: &mut Stage) -> Option<Wait>;
    fn go_on(&mut self, label: &mut Label, stage: &mut Stage) -> Option<Wait>;
}

macro_rules! bends {
    ($own:ty, [$($field:ident),*], $($is_its_own:ident)?) => {
        impl Bends for $own {
            fn choose(&mut self, dice: &mut Dice) {
                $(self.$field = much(dice);)*
            }

            fn enable(&mut self, on: bool) {
                if on { self.on_enable() } else { self.on_disable() }
            }

            fn hear(&mut self, _is_its_own: bool) {
                if self.listens() {
                    self.on_text_changed($({ let $is_its_own = _is_its_own; $is_its_own })?);
                }
            }

            fn start(&mut self, label: &mut Label, dice: &mut Dice, stage: &mut Stage) -> Option<Wait> {
                self.start(label, &mut Library(dice), stage)
            }

            fn go_on(&mut self, label: &mut Label, stage: &mut Stage) -> Option<Wait> {
                self.animate_vertex_colors(label, stage)
            }
        }
    };
}

bends!(VertexJitter, [angle_multiplier, speed_multiplier, curve_scale], own);
bends!(VertexZoom, [angle_multiplier, speed_multiplier, curve_scale], own);
bends!(VertexShakeA, [angle_multiplier, speed_multiplier, scale_multiplier, rotation_multiplier],);
bends!(VertexShakeB, [angle_multiplier, speed_multiplier, curve_scale],);

impl Bends for VertexColorCycler {
    fn choose(&mut self, _: &mut Dice) {}

    fn start(&mut self, label: &mut Label, _: &mut Dice, stage: &mut Stage) -> Option<Wait> {
        self.start(label, stage)
    }

    fn go_on(&mut self, label: &mut Label, stage: &mut Stage) -> Option<Wait> {
        self.animate_vertex_colors(label, stage)
    }
}

fn bend<T: Bends>(row: &str) {
    compare(row, |dice, answers| {
        let mut stage = Stage::begin(dice);
        let (mut label, mut own) = (a_label(), T::default());
        own.choose(dice);
        lay_out(dice, &mut label);
        own.enable(true);
        let mut wait = own.start(&mut label, dice, &mut stage);
        tell_the_wait(answers, wait);
        tell_the_shapes(answers, &label);
        let mut listens = true;
        for _ in 0..8 {
            if wait.is_none() {
                break;
            }
            match dice.roll(6) {
                0 => {
                    lay_out(dice, &mut label);
                    own.hear(true);
                }
                1 => own.hear(false),
                2 => {
                    listens = !listens;
                    own.enable(listens);
                }
                3 => own.choose(dice),
                _ => {}
            }
            wait = own.go_on(&mut label, &mut stage);
            tell_the_wait(answers, wait);
            tell_the_shapes(answers, &label);
        }
    });
}

#[test]
fn letters_move_and_change_color_as_in_the_game() {
    bend::<VertexJitter>("TMPro.Examples.VertexJitter");
    bend::<VertexZoom>("TMPro.Examples.VertexZoom");
    bend::<VertexShakeA>("TMPro.Examples.VertexShakeA");
    bend::<VertexShakeB>("TMPro.Examples.VertexShakeB");
    bend::<VertexColorCycler>("TMPro.Examples.VertexColorCycler");
}

pub fn steps(dice: &mut Dice) -> Curve {
    let pauses = dice.some(1, 3, |dice, _| dice.of(&[0.25_f32, 0.5]));
    let mut times = vec![0.0];
    for pause in pauses {
        times.push(times[times.len() - 1] + pause);
    }
    let key = |time| {
        let value = dice.of(&[-2.0, -0.5, 0.0, 0.3, 1.0, 1.7]);
        Key { time, value, slope_in: f32::INFINITY, slope_out: f32::INFINITY }
    };
    Curve { keys: times.into_iter().map(key).collect() }
}

trait Bows: Default {
    fn choose(&mut self, dice: &mut Dice);
    fn curve(&mut self) -> &mut Curve;
    fn start(&mut self, label: &mut Label, dice: &mut Dice, stage: &mut Stage) -> Wait;
    fn go_on(&mut self, label: &mut Label, dice: &mut Dice, stage: &mut Stage) -> Wait;
}

macro_rules! bows {
    ($own:ty, [$($field:ident),*]) => {
        impl Bows for $own {
            fn choose(&mut self, dice: &mut Dice) {
                $(self.$field = much(dice);)*
            }

            fn curve(&mut self) -> &mut Curve {
                &mut self.vertex_curve
            }

            fn start(&mut self, label: &mut Label, dice: &mut Dice, stage: &mut Stage) -> Wait {
                self.start(label, &mut Library(dice), stage)
            }

            fn go_on(&mut self, label: &mut Label, dice: &mut Dice, stage: &mut Stage) -> Wait {
                self.warp_text(label, &mut Library(dice), stage)
            }
        }
    };
}

bows!(WarpTextExample, [curve_scale]);
bows!(SkewTextExample, [curve_scale, shear_amount]);

fn bow<T: Bows>(row: &str) {
    compare(row, |dice, answers| {
        let mut stage = Stage::begin(dice);
        let (mut label, mut own) = (a_label(), T::default());
        own.curve().keys.iter_mut().for_each(|key| key.slope_out = f32::INFINITY);
        if dice.chance() {
            *own.curve() = steps(dice);
        }
        own.choose(dice);
        lay_out(dice, &mut label);
        let wait = own.start(&mut label, dice, &mut stage);
        tell_the_wait(answers, Some(wait));
        tell_the_shapes(answers, &label);
        for _ in 0..6 {
            match dice.roll(5) {
                0 => label.have_properties_changed = true,
                1 => *own.curve() = steps(dice),
                2 => own.choose(dice),
                _ => {}
            }
            let wait = own.go_on(&mut label, dice, &mut stage);
            tell_the_wait(answers, Some(wait));
            tell_the_shapes(answers, &label);
        }
    });
}

#[test]
fn texts_bend_along_a_curve_as_in_the_game() {
    bow::<WarpTextExample>("TMPro.Examples.WarpTextExample");
    bow::<SkewTextExample>("TMPro.Examples.SkewTextExample");
}

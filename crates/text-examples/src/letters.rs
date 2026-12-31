use std::ops::Range;

use sf_maps::{Curve, Key, evaluate};
use sf_physics::math::{Vec3, vec3};
use sf_physics::script::{cross, direction, dot};
use sf_runtime::math::acos;

use crate::engine::Engine;
use crate::label::Label;
use crate::mathf::equals;
use crate::matrix::Matrix;

pub const ONE: Vec3 = vec3(1.0, 1.0, 1.0);
const TO_DEGREES: f32 = 57.295_78;
const A_LITTLE_FURTHER: f32 = 0.0001;

pub fn corners(first: usize) -> Range<usize> {
    first..first + 4
}

fn half(own: Vec3) -> Vec3 {
    own.map(|part| part / 2.0)
}

pub fn middle_of(vertices: &[Vec3], first: usize) -> Vec3 {
    half(vertices[first] + vertices[first + 2])
}

pub fn letter_of<T>(all: &[T], first: usize) -> Option<&[T]> {
    all.get(corners(first))
}

pub fn flat(own: Vec3) -> Vec3 {
    vec3(own.x, own.y, 0.0)
}

pub fn middle_of_a_line(label: &Label, line: usize) -> Vec3 {
    let line = label.info.lines[line];
    let (first, last) = (line.first_character_index, line.last_character_index);
    half(label.info.characters[first].bottom_left + label.info.characters[last].top_right)
}

pub fn has_the_same_second_key(one: &Curve, other: &Curve) -> bool {
    equals(one.keys[1].value, other.keys[1].value)
}

pub fn follow_the_curve(label: &Label, curve: &Curve, scale: f32, x: f32, engine: &impl Engine) -> Matrix {
    let [least, most] = [label.bounds.min().x, label.bounds.max().x].map(f64::from);
    let share = ((f64::from(x) - least) / (most - least)) as f32;
    let next = share + A_LITTLE_FURTHER;
    let [y, next_y] = [share, next].map(|share| evaluate(curve, share) * scale);
    let ahead = vec3(1.0, 0.0, 0.0);
    let next_x = (f64::from(next) * (most - least) + least) as f32;
    let along = vec3(next_x, next_y, 0.0) - vec3(x, y, 0.0);
    let degrees = acos(f64::from(dot(ahead, direction(along)))) as f32 * TO_DEGREES;
    let degrees = if cross(ahead, along).z > 0.0 { degrees } else { 360.0 - degrees };
    Matrix::trs(vec3(0.0, y, 0.0), engine.turned_by_degrees(vec3(0.0, 0.0, degrees)), ONE)
}

pub fn waves() -> Curve {
    let key = |time, value| Key { time, value, slope_in: 0.0, slope_out: 0.0 };
    Curve { keys: vec![key(0.0, 0.0), key(0.25, 2.0), key(0.5, 0.0), key(0.75, 2.0), key(1.0, 0.0)] }
}

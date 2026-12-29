//! The engine solves four constraints in one go. Arrays that are written out like here become the same instructions.

use std::ops::{Add, Mul, Sub};

use crate::constraint::Motion;
use crate::math::{Mat33, Vec3};
use crate::rounds::Bodies;

pub const AT_ONCE: usize = 4;

#[derive(Clone, Copy, Debug, Default)]
#[repr(align(16))]
pub struct Four(pub [f32; AT_ONCE]);

#[derive(Clone, Copy, Debug, Default)]
pub struct Four3 {
    x: Four,
    y: Four,
    z: Four,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Four33 {
    columns: [Four3; 3],
}

#[derive(Clone, Copy, Debug, Default)]
pub struct FourMotions {
    velocity: Four3,
    spin: Four3,
}

#[derive(Clone, Copy, Debug, Default)]
struct Packed {
    velocity: Four,
    spin: Four,
}

#[derive(Clone, Debug, Default)]
pub struct Motions {
    of_bodies: Vec<Packed>,
}

#[derive(Clone, Copy, Debug)]
pub struct Places([[usize; AT_ONCE]; 2]);

impl Four {
    pub fn all(value: f32) -> Self {
        Self([value; AT_ONCE])
    }

    pub fn of<T>([a, b, c, d]: [&T; AT_ONCE], part: impl Fn(&T) -> f32) -> Self {
        Self([part(a), part(b), part(c), part(d)])
    }

    #[must_use]
    pub fn at_least(self, least: Self) -> Self {
        self.with(least, |value, least| if value > least { value } else { least })
    }

    #[must_use]
    pub fn at_most(self, most: Self) -> Self {
        self.with(most, |value, most| if value < most { value } else { most })
    }

    #[must_use]
    pub fn one_over_or_nothing(self) -> Self {
        self.with(Self::all(1.0), |value, one| if value > 0.0 { one / value } else { 0.0 })
    }

    #[must_use]
    pub fn with(self, other: Self, both: impl Fn(f32, f32) -> f32) -> Self {
        let ([a, b, c, d], [e, f, g, h]) = (self.0, other.0);
        Self([both(a, e), both(b, f), both(c, g), both(d, h)])
    }

    fn packed(Vec3 { x, y, z }: Vec3) -> Self {
        Self([x, y, z, 0.0])
    }

    fn unpacked(self) -> Vec3 {
        let [x, y, z, _] = self.0;
        Vec3 { x, y, z }
    }
}

impl Add for Four {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        self.with(other, |one, other| one + other)
    }
}

impl Sub for Four {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        self.with(other, |one, other| one - other)
    }
}

impl Mul for Four {
    type Output = Self;

    fn mul(self, other: Self) -> Self {
        self.with(other, |one, other| one * other)
    }
}

impl Four3 {
    pub fn of<T>([a, b, c, d]: [&T; AT_ONCE], part: impl Fn(&T) -> Vec3) -> Self {
        let (a, b, c, d) = (part(a), part(b), part(c), part(d));
        Self { x: Four([a.x, b.x, c.x, d.x]), y: Four([a.y, b.y, c.y, d.y]), z: Four([a.z, b.z, c.z, d.z]) }
    }

    pub fn at(&self, place: usize) -> Vec3 {
        Vec3 { x: self.x.0[place], y: self.y.0[place], z: self.z.0[place] }
    }

    #[must_use]
    pub fn multiply(self, other: Self) -> Self {
        Self { x: self.x * other.x, y: self.y * other.y, z: self.z * other.z }
    }

    pub fn sum(self) -> Four {
        (self.x + self.y) + self.z
    }

    pub fn dot(self, other: Self) -> Four {
        self.multiply(other).sum()
    }

    fn packed([a, b, c, d]: [Four; AT_ONCE]) -> Self {
        Self {
            x: Four([a.0[0], b.0[0], c.0[0], d.0[0]]),
            y: Four([a.0[1], b.0[1], c.0[1], d.0[1]]),
            z: Four([a.0[2], b.0[2], c.0[2], d.0[2]]),
        }
    }

    fn unpacked(&self) -> [Four; AT_ONCE] {
        let (x, y, z) = (self.x.0, self.y.0, self.z.0);
        [
            Four([x[0], y[0], z[0], 0.0]),
            Four([x[1], y[1], z[1], 0.0]),
            Four([x[2], y[2], z[2], 0.0]),
            Four([x[3], y[3], z[3], 0.0]),
        ]
    }
}

impl Mul<Four> for Four3 {
    type Output = Self;

    fn mul(self, factor: Four) -> Self {
        Self { x: self.x * factor, y: self.y * factor, z: self.z * factor }
    }
}

impl Add for Four3 {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self { x: self.x + other.x, y: self.y + other.y, z: self.z + other.z }
    }
}

impl Sub for Four3 {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        Self { x: self.x - other.x, y: self.y - other.y, z: self.z - other.z }
    }
}

impl Four33 {
    pub fn of<T>(parts: [&T; AT_ONCE], part: impl Fn(&T) -> &Mat33) -> Self {
        Self { columns: [0, 1, 2].map(|column| Four3::of(parts, |own| part(own).columns[column])) }
    }

    pub fn transform(&self, v: Four3) -> Four3 {
        let [a, b, c] = self.columns;
        a * v.x + b * v.y + c * v.z
    }
}

impl FourMotions {
    pub fn speed_along(&self, linear: Four3, turning: Four3) -> Four {
        self.velocity.dot(linear) + self.spin.dot(turning)
    }

    pub fn velocity_along(&self, axis: Four3) -> Four {
        self.velocity.dot(axis)
    }

    pub fn spin_along(&self, arm: Four3) -> Four {
        self.spin.dot(arm)
    }

    pub fn push(&mut self, by: Four3) {
        self.velocity = by + self.velocity;
    }

    pub fn push_back(&mut self, by: Four3) {
        self.velocity = self.velocity - by;
    }

    pub fn turn(&mut self, by: Four3) {
        self.spin = by + self.spin;
    }

    pub fn turn_back(&mut self, by: Four3) {
        self.spin = self.spin - by;
    }
}

impl Places {
    /// What is held or never moves stands behind the bodies and keeps still.
    pub fn of([a, b, c, d]: [Bodies; AT_ONCE], body_count: usize) -> Self {
        let place = |body: Option<usize>| body.unwrap_or(body_count);
        Self([0, 1].map(|side| [place(a[side]), place(b[side]), place(c[side]), place(d[side])]))
    }
}

impl Motions {
    pub fn follow(&mut self, bodies: impl Iterator<Item = Motion>) {
        self.of_bodies.clear();
        let packed = |Motion { velocity, spin }| Packed { velocity: Four::packed(velocity), spin: Four::packed(spin) };
        self.of_bodies.extend(bodies.map(packed));
        self.of_bodies.push(Packed::default());
    }

    pub fn of(&self, body: usize) -> Motion {
        let Packed { velocity, spin } = self.of_bodies[body];
        Motion { velocity: velocity.unpacked(), spin: spin.unpacked() }
    }

    pub fn solve_alone(&mut self, [a, b]: Bodies, solve: impl FnOnce(&mut Motion, &mut Motion)) {
        let mut motion_a = a.map_or(Motion::default(), |a| self.of(a));
        let mut motion_b = b.map_or(Motion::default(), |b| self.of(b));
        solve(&mut motion_a, &mut motion_b);
        for (body, Motion { velocity, spin }) in [(a, motion_a), (b, motion_b)] {
            if let Some(body) = body {
                self.of_bodies[body] = Packed { velocity: Four::packed(velocity), spin: Four::packed(spin) };
            }
        }
    }

    pub fn solve_together(&mut self, places: &Places, solve: impl FnOnce(&mut FourMotions, &mut FourMotions)) {
        let (mut a, mut b) = (self.gather(places.0[0]), self.gather(places.0[1]));
        solve(&mut a, &mut b);
        self.scatter(places.0[0], &a);
        self.scatter(places.0[1], &b);
    }

    fn gather(&self, [a, b, c, d]: [usize; AT_ONCE]) -> FourMotions {
        let (a, b, c, d) = (&self.of_bodies[a], &self.of_bodies[b], &self.of_bodies[c], &self.of_bodies[d]);
        FourMotions {
            velocity: Four3::packed([a.velocity, b.velocity, c.velocity, d.velocity]),
            spin: Four3::packed([a.spin, b.spin, c.spin, d.spin]),
        }
    }

    fn scatter(&mut self, places: [usize; AT_ONCE], motions: &FourMotions) {
        let (velocities, spins) = (motions.velocity.unpacked(), motions.spin.unpacked());
        for ((place, velocity), spin) in places.into_iter().zip(velocities).zip(spins) {
            self.of_bodies[place] = Packed { velocity, spin };
        }
    }
}

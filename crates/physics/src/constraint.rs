//! PhysX 3.3.3, which the game has, solves on whole velocities and world-space spin. Version 3.4 solves on changes, which
//! is the same on paper and gives other last bits.

use crate::friction::{Held, Patch, Surface};
use crate::manifold::Contact;
use crate::math::{Mat33, Transform, Vec3, vec3};
use crate::sse;

const ALREADY_SLIDING: f32 = 0.1;
const STEEP: f32 = 0.707_106_77;
const SOFTNESS: f32 = 0.8;

#[derive(Clone, Copy, Debug)]
pub struct Mover {
    pub velocity: Vec3,
    pub spin: Vec3,
    pub inverse_mass: f32,
    pub inverse_inertia: Mat33,
    pub center: Transform,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Motion {
    pub velocity: Vec3,
    pub spin: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Arithmetic<'a> {
    Alone,
    FourAtOnce { most_points: &'a [usize] },
}

#[derive(Clone, Debug)]
pub struct Constraint {
    four_at_once: bool,
    pub bodies: [Option<usize>; 2],
    inverse_masses: [f32; 2],
    pub sides: Vec<Side>,
}

#[derive(Clone, Debug)]
pub struct Side {
    normal: Vec3,
    points: Vec<Row>,
    friction: Vec<FrictionRow>,
    surface: Surface,
    pub broken: bool,
}

struct Pushed<'a> {
    motions: [&'a mut Motion; 2],
    inverse_masses: [f32; 2],
    is_static: bool,
}

#[derive(Clone, Copy, Debug)]
struct Row {
    arm_a: Vec3,
    arm_b: Vec3,
    turn_a: Vec3,
    turn_b: Vec3,
    velocity_scale: f32,
    error: f32,
    unbiased_error: f32,
    impulse: f32,
}

#[derive(Clone, Copy, Debug)]
struct FrictionRow {
    axis: Vec3,
    arm_a: Vec3,
    arm_b: Vec3,
    turn_a: Vec3,
    turn_b: Vec3,
    velocity_scale: f32,
    bias: f32,
    impulse: f32,
}

pub struct Rates {
    pub per_second: f32,
    pub bounce_threshold: f32,
}

impl Constraint {
    pub fn new(bodies: [Option<usize>; 2], movers: [&Mover; 2], held: &[Held], rates: &Rates, how: Arithmetic) -> Self {
        let four = how != Arithmetic::Alone;
        let mut sides: Vec<Side> = held.iter().map(|held| Side::new(movers, held, rates, four)).collect();
        if let Arithmetic::FourAtOnce { most_points } = how {
            for (index, most) in most_points.iter().enumerate() {
                if index == sides.len() {
                    let last = &sides[index - 1];
                    let points = last.points[last.points.len() - 1..].to_vec();
                    sides.push(Side { points, friction: vec![], ..last.clone() });
                }
                let points = &mut sides[index].points;
                points.resize(*most, points[points.len() - 1]);
            }
        }
        Self { four_at_once: four, bodies, inverse_masses: movers.map(|mover| mover.inverse_mass), sides }
    }

    pub fn solve(&mut self, a: &mut Motion, b: &mut Motion, with_friction: bool) {
        let is_static = self.bodies[1].is_none();
        let mut pushed = Pushed { motions: [a, b], inverse_masses: self.inverse_masses, is_static };
        for side in &mut self.sides {
            let total = if self.four_at_once { side.push_in_a_batch(&mut pushed) } else { side.push(&mut pushed) };
            if with_friction {
                side.rub(&mut pushed, total, self.four_at_once);
            }
        }
    }

    pub fn drop_bias(&mut self) {
        for side in &mut self.sides {
            for row in &mut side.points {
                row.error = row.unbiased_error;
            }
            for row in &mut side.friction {
                row.bias = 0.0;
            }
        }
    }
}

impl Side {
    fn new([a, b]: [&Mover; 2], Held { points, patch }: &Held, rates: &Rates, four: bool) -> Self {
        let normal = points[0].normal;
        let squared = if four { 1.0 } else { sse::dot(normal, normal) };
        let masses = [a.inverse_mass * squared, -b.inverse_mass * squared];
        let surface = patch.surface;
        Self {
            normal,
            points: points.iter().map(|point| row(point, normal, masses, [a, b], surface, rates, four)).collect(),
            friction: friction_rows(normal, [a, b], patch, rates, four),
            surface,
            broken: false,
        }
    }

    fn push(&mut self, Pushed { motions: [a, b], inverse_masses, is_static }: &mut Pushed) -> f32 {
        let [step_a, step_b] = inverse_masses.map(|mass| self.normal * mass);
        let mut total = 0.0;
        for row in &mut self.points {
            let speed = relative_speed(a, b, self.normal, [row.arm_a, row.arm_b], *is_static);
            let change = row.push(speed);
            a.velocity = step_a * change + a.velocity;
            a.spin = row.turn_a * change + a.spin;
            if !*is_static {
                b.velocity -= step_b * change;
                b.spin -= row.turn_b * change;
            }
            total += row.impulse;
        }
        total
    }

    fn push_in_a_batch(&mut self, Pushed { motions: [a, b], inverse_masses, is_static }: &mut Pushed) -> f32 {
        let [mass_a, mass_b] = *inverse_masses;
        let (mut speed_a, mut speed_b) = (sse::dot(a.velocity, self.normal), sse::dot(b.velocity, self.normal));
        let (mut total, mut changed) = (0.0, 0.0);
        for row in &mut self.points {
            let of_a = speed_a + sse::dot(a.spin, row.arm_a);
            let speed = if *is_static { of_a } else { of_a - (speed_b + sse::dot(b.spin, row.arm_b)) };
            let change = row.push(speed);
            changed += change;
            speed_a += mass_a * change;
            a.spin = row.turn_a * change + a.spin;
            if !*is_static {
                speed_b -= mass_b * change;
                b.spin -= row.turn_b * change;
            }
            total += row.impulse;
        }
        a.velocity = self.normal * (changed * mass_a) + a.velocity;
        if !*is_static {
            b.velocity -= self.normal * (changed * mass_b);
        }
        total
    }

    fn rub(&mut self, Pushed { motions: [a, b], inverse_masses, is_static }: &mut Pushed, total: f32, four: bool) {
        let [mass_a, mass_b] = *inverse_masses;
        let (holds, slides) = (self.surface.static_friction * total, self.surface.dynamic_friction * total);
        // Version 3.3.3 never lets a batch of four hold at more than the dynamic limit.
        let most = if four { slides } else { holds };
        for row in &mut self.friction {
            let speed = relative_speed(a, b, row.axis, [row.arm_a, row.arm_b], *is_static);
            let wanted = (row.impulse - row.bias * row.velocity_scale) - speed * row.velocity_scale;
            self.broken |= wanted.abs() > holds;
            let impulse = if wanted.abs() > most { slides.min((-slides).max(wanted)) } else { wanted };
            let change = impulse - row.impulse;
            row.impulse = impulse;
            a.velocity = if four { row.axis * (change * mass_a) } else { (row.axis * mass_a) * change } + a.velocity;
            a.spin = row.turn_a * change + a.spin;
            if !*is_static {
                b.velocity -= if four { row.axis * (change * mass_b) } else { (row.axis * mass_b) * change };
                b.spin -= row.turn_b * change;
            }
        }
    }
}

impl Row {
    fn push(&mut self, speed: f32) -> f32 {
        let wanted = (self.error - speed * self.velocity_scale).max(-self.impulse);
        let impulse = self.impulse + wanted;
        let change = impulse - self.impulse;
        self.impulse = impulse;
        change
    }
}

fn relative_speed(a: &Motion, b: &Motion, axis: Vec3, [arm_a, arm_b]: [Vec3; 2], is_static: bool) -> f32 {
    let of_a = sse::dot(a.velocity, axis) + sse::dot(a.spin, arm_a);
    if is_static { of_a } else { of_a - (sse::dot(b.velocity, axis) + sse::dot(b.spin, arm_b)) }
}

fn row(
    contact: &Contact,
    normal: Vec3,
    [mass_a, mass_b]: [f32; 2],
    [a, b]: [&Mover; 2],
    surface: Surface,
    rates: &Rates,
    four: bool,
) -> Row {
    let arm_a = (contact.point - a.center.position).cross(normal);
    let arm_b = (contact.point - b.center.position).cross(normal);
    let (turn_a, turn_b) = (sse::times(&a.inverse_inertia, arm_a), sse::times(&b.inverse_inertia, arm_b));
    let response = (mass_a + sse::dot(arm_a, turn_a)) + (sse::dot(arm_b, turn_b) - mass_b);
    let velocity_scale = if response > 0.0 { 1.0 / response } else { 0.0 };
    let depth = contact.separation;
    let bias = velocity_scale * (depth * (rates.per_second * SOFTNESS)).max(-f32::MAX);
    let (of_a, of_b) = (sse::dot(normal, a.velocity), sse::dot(normal, b.velocity));
    let (turn_of_a, turn_of_b) = (sse::dot(arm_a, a.spin), sse::dot(arm_b, b.spin));
    let speed = if four { ((of_a - of_b) + turn_of_a) - turn_of_b } else { (of_a + turn_of_a) - (of_b + turn_of_b) };
    let bounces = surface.bounce > 0.0 && rates.bounce_threshold > speed && -speed > depth * rates.per_second;
    let (bias, target) = if bounces { (0.0, -speed * surface.bounce) } else { (bias, 0.0) };
    Row {
        arm_a,
        arm_b,
        turn_a,
        turn_b,
        velocity_scale,
        error: target * velocity_scale + -bias,
        unbiased_error: target * velocity_scale + if bounces { 0.0 } else { -bias.max(0.0) },
        impulse: 0.0,
    }
}

fn friction_rows(normal: Vec3, [a, b]: [&Mover; 2], patch: &Patch, rates: &Rates, four: bool) -> Vec<FrictionRow> {
    let sliding = a.velocity - b.velocity;
    let along = if four {
        sliding - normal * (sse::dot(normal, a.velocity) - sse::dot(normal, b.velocity))
    } else {
        sliding - normal * sse::dot(normal, sliding)
    };
    let fallback = if STEEP > normal.x.abs() { vec3(0.0, -normal.z, normal.y) } else { vec3(-normal.y, normal.x, 0.0) };
    let first = if sse::dot(along, along) > ALREADY_SLIDING { along } else { fallback };
    let first = if four { first * (1.0 / sse::dot(first, first).sqrt()) } else { sse::normalized(first) };
    let second = normal.cross(first);
    let mut rows = Vec::with_capacity(patch.anchors.len() * 2);
    for anchor in &patch.anchors {
        let reach_a = sse::rotate(a.center.rotation, anchor.on_a);
        let reach_b = sse::rotate(b.center.rotation, anchor.on_b);
        let slip = (reach_a + a.center.position) - (reach_b + b.center.position);
        for axis in [first, second] {
            let (arm_a, arm_b) = (reach_a.cross(axis), reach_b.cross(axis));
            let (turn_a, turn_b) = (sse::times(&a.inverse_inertia, arm_a), sse::times(&b.inverse_inertia, arm_b));
            let response = (a.inverse_mass + sse::dot(arm_a, turn_a)) + (sse::dot(arm_b, turn_b) + b.inverse_mass);
            rows.push(FrictionRow {
                axis,
                arm_a,
                arm_b,
                turn_a,
                turn_b,
                velocity_scale: if response > 0.0 { SOFTNESS / response } else { 0.0 },
                bias: sse::dot(axis, slip) * rates.per_second,
                impulse: 0.0,
            });
        }
    }
    rows
}

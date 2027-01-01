//! PhysX 3.3.3, which the game has, solves on whole velocities and world-space spin. Version 3.4 solves on changes, which
//! is the same on paper and gives other last bits.

use crate::four::{AT_ONCE, Four, Four3, FourMotions};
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
    pub bodies: [Option<usize>; 2],
    inverse_masses: [f32; 2],
    pub sides: Vec<Side>,
    pushes_only_the_first: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    OnTheGround,
    BetweenBodies,
    WithoutFriction,
}

#[derive(Clone, Debug)]
pub struct FourConstraints {
    inverse_masses: [Four; 2],
    pub sides: Vec<FourSides>,
}

#[derive(Clone, Debug)]
pub struct FourSides {
    normal: Four3,
    points: Vec<FourPoints>,
    friction: Vec<FourFrictions>,
    static_friction: Four,
    dynamic_friction: Four,
    pub broken: [bool; AT_ONCE],
}

#[derive(Clone, Copy, Debug)]
struct FourPoints {
    arms: [Four3; 2],
    turns: [Four3; 2],
    velocity_scale: Four,
    error: Four,
    unbiased_error: Four,
    impulse: Four,
}

#[derive(Clone, Copy, Debug)]
struct FourFrictions {
    axis: Four3,
    arms: [Four3; 2],
    turns: [Four3; 2],
    velocity_scale: Four,
    bias: Four,
    impulse: Four,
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

#[derive(Clone, Copy, Debug, Default)]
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
        let inverse_masses = movers.map(|mover| mover.inverse_mass);
        Self { bodies, inverse_masses, sides, pushes_only_the_first: bodies[1].is_none() }
    }

    fn kind(&self) -> Kind {
        match self.bodies[1] {
            _ if self.sides[0].friction.is_empty() => Kind::WithoutFriction,
            Some(_) => Kind::BetweenBodies,
            None => Kind::OnTheGround,
        }
    }

    /// A quirk of the engine: one function solves all contacts of a group, chosen by the first of them. That of a contact
    /// with the ground pushes one body only. It looks for two bodies that rub in the group and then takes another one, but
    /// not for two that touch without friction, so the second of those two counts as the ground.
    pub fn solve_alike(group: &mut [Self]) {
        let has = |kind: Kind| group.iter().any(|own| own.kind() == kind);
        if group.first().is_some_and(|first| first.kind() == Kind::OnTheGround) && !has(Kind::BetweenBodies) {
            for own in group {
                own.pushes_only_the_first = true;
            }
        }
    }

    pub fn solve(&mut self, a: &mut Motion, b: &mut Motion, with_friction: bool) {
        let (inverse_masses, is_static) = (self.inverse_masses, self.pushes_only_the_first);
        let mut pushed = Pushed { motions: [a, b], inverse_masses, is_static };
        for side in &mut self.sides {
            let total = side.push(&mut pushed);
            if with_friction {
                side.rub(&mut pushed, total);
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
    fn new([a, b]: [&Mover; 2], Held { points, surface, patch, .. }: &Held, rates: &Rates, four: bool) -> Self {
        let normal = points[0].normal;
        let squared = if four { 1.0 } else { sse::dot(normal, normal) };
        let masses = [a.inverse_mass * squared, -b.inverse_mass * squared];
        let surface = *surface;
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

    fn rub(&mut self, Pushed { motions: [a, b], inverse_masses, is_static }: &mut Pushed, total: f32) {
        let [mass_a, mass_b] = *inverse_masses;
        let (holds, slides) = (self.surface.static_friction * total, self.surface.dynamic_friction * total);
        for row in &mut self.friction {
            let speed = relative_speed(a, b, row.axis, [row.arm_a, row.arm_b], *is_static);
            let wanted = (row.impulse - row.bias * row.velocity_scale) - speed * row.velocity_scale;
            let slips = wanted.abs() > holds;
            self.broken |= slips;
            let impulse = if slips { slides.min((-slides).max(wanted)) } else { wanted };
            let change = impulse - row.impulse;
            row.impulse = impulse;
            a.velocity = (row.axis * mass_a) * change + a.velocity;
            a.spin = row.turn_a * change + a.spin;
            if !*is_static {
                b.velocity -= (row.axis * mass_b) * change;
                b.spin -= row.turn_b * change;
            }
        }
    }
}

impl FourConstraints {
    pub fn of(four: [&Constraint; AT_ONCE]) -> Self {
        let sides = (0..four[0].sides.len()).map(|side| FourSides::of(four.map(|constraint| &constraint.sides[side])));
        Self {
            inverse_masses: [0, 1].map(|body| Four::of(four, |constraint| constraint.inverse_masses[body])),
            sides: sides.collect(),
        }
    }

    pub fn solve(&mut self, a: &mut FourMotions, b: &mut FourMotions, with_friction: bool) {
        for side in &mut self.sides {
            let total = side.push(self.inverse_masses, a, b);
            if with_friction {
                side.rub(self.inverse_masses, a, b, total);
            }
        }
    }

    pub fn drop_bias(&mut self) {
        for side in &mut self.sides {
            for row in &mut side.points {
                row.error = row.unbiased_error;
            }
            for row in &mut side.friction {
                row.bias = Four::default();
            }
        }
    }
}

impl FourSides {
    fn of(four: [&Side; AT_ONCE]) -> Self {
        let points = (0..four[0].points.len()).map(|point| FourPoints::of(four.map(|side| &side.points[point])));
        let frictions = four.iter().map(|side| side.friction.len()).max().unwrap_or_default();
        let nothing = FrictionRow::default();
        let friction =
            (0..frictions).map(|row| FourFrictions::of(four.map(|side| side.friction.get(row).unwrap_or(&nothing))));
        Self {
            normal: Four3::of(four, |side| side.normal),
            points: points.collect(),
            friction: friction.collect(),
            static_friction: Four::of(four, |side| side.surface.static_friction),
            dynamic_friction: Four::of(four, |side| side.surface.dynamic_friction),
            broken: [false; AT_ONCE],
        }
    }

    fn push(&mut self, [mass_a, mass_b]: [Four; 2], a: &mut FourMotions, b: &mut FourMotions) -> Four {
        let (mut speed_a, mut speed_b) = (a.velocity_along(self.normal), b.velocity_along(self.normal));
        let (mut total, mut changed) = (Four::default(), Four::default());
        for row in &mut self.points {
            let speed = (speed_a + a.spin_along(row.arms[0])) - (speed_b + b.spin_along(row.arms[1]));
            let none = Four::default();
            let wanted = (row.error - speed * row.velocity_scale).at_least(none - row.impulse);
            let impulse = row.impulse + wanted;
            let change = impulse - row.impulse;
            row.impulse = impulse;
            changed = changed + change;
            speed_a = speed_a + mass_a * change;
            speed_b = speed_b - mass_b * change;
            a.turn(row.turns[0] * change);
            b.turn_back(row.turns[1] * change);
            total = total + impulse;
        }
        a.push(self.normal * (changed * mass_a));
        b.push_back(self.normal * (changed * mass_b));
        total
    }

    /// Version 3.3.3 never lets a batch of four hold at more than the dynamic limit.
    fn rub(&mut self, [mass_a, mass_b]: [Four; 2], a: &mut FourMotions, b: &mut FourMotions, total: Four) {
        let (holds, slides) = (self.static_friction * total, self.dynamic_friction * total);
        for row in &mut self.friction {
            let speed = a.speed_along(row.axis, row.arms[0]) - b.speed_along(row.axis, row.arms[1]);
            let wanted = (row.impulse - row.bias * row.velocity_scale) - speed * row.velocity_scale;
            for (broken, (wanted, holds)) in self.broken.iter_mut().zip(wanted.0.into_iter().zip(holds.0)) {
                *broken |= wanted.abs() > holds;
            }
            let within = wanted.at_least(Four::default() - slides).at_most(slides);
            let impulse = Four(std::array::from_fn(|place| {
                let wanted = wanted.0[place];
                if wanted.abs() > slides.0[place] { within.0[place] } else { wanted }
            }));
            let change = impulse - row.impulse;
            row.impulse = impulse;
            a.push(row.axis * (change * mass_a));
            a.turn(row.turns[0] * change);
            b.push_back(row.axis * (change * mass_b));
            b.turn_back(row.turns[1] * change);
        }
    }
}

impl FourPoints {
    fn of(four: [&Row; AT_ONCE]) -> Self {
        Self {
            arms: [Four3::of(four, |row| row.arm_a), Four3::of(four, |row| row.arm_b)],
            turns: [Four3::of(four, |row| row.turn_a), Four3::of(four, |row| row.turn_b)],
            velocity_scale: Four::of(four, |row| row.velocity_scale),
            error: Four::of(four, |row| row.error),
            unbiased_error: Four::of(four, |row| row.unbiased_error),
            impulse: Four::of(four, |row| row.impulse),
        }
    }
}

impl FourFrictions {
    fn of(four: [&FrictionRow; AT_ONCE]) -> Self {
        Self {
            axis: Four3::of(four, |row| row.axis),
            arms: [Four3::of(four, |row| row.arm_a), Four3::of(four, |row| row.arm_b)],
            turns: [Four3::of(four, |row| row.turn_a), Four3::of(four, |row| row.turn_b)],
            velocity_scale: Four::of(four, |row| row.velocity_scale),
            bias: Four::of(four, |row| row.bias),
            impulse: Four::of(four, |row| row.impulse),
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
    let mut rows = Vec::with_capacity(4);
    for anchor in patch.anchors.iter() {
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

#[cfg(test)]
mod tests {
    use super::{Arithmetic, Constraint, Motion, Mover, Rates};
    use crate::friction::{Combine, Surface, held};
    use crate::manifold::Contact;
    use crate::math::{Mat33, Quat, Transform, Vec3, vec3};
    use crate::merge::Point;

    const SURFACE: Surface = Surface {
        static_friction: 0.4,
        dynamic_friction: 0.4,
        bounce: 0.0,
        friction_combine: Combine::Average,
        bounce_combine: Combine::Average,
    };
    const RUBS: f32 = 0.0;
    const TOO_FAR_TO_RUB: f32 = 0.0407;

    fn mover(inverse_mass: f32) -> Mover {
        let inverse_inertia = Mat33::from_quat(Quat::IDENTITY);
        Mover { velocity: Vec3::ZERO, spin: Vec3::ZERO, inverse_mass, inverse_inertia, center: Transform::IDENTITY }
    }

    fn contact(other: Option<usize>, separation: f32) -> Constraint {
        let [a, b] = [mover(1.0), mover(if other.is_some() { 1.0 } else { 0.0 })];
        let contact = Contact { point: Vec3::ZERO, normal: vec3(0.0, 1.0, 0.0), separation };
        let held = held(&[], &[Point { contact, surfaces: [SURFACE; 2] }], [&a.center, &b.center], false);
        let rates = Rates { per_second: 60.0, bounce_threshold: -2.0 };
        Constraint::new([Some(0), other], [&a, &b], &held, &rates, Arithmetic::Alone)
    }

    fn speed_of_the_second_when_hit_in(mut group: Vec<Constraint>, hit: usize) -> f32 {
        Constraint::solve_alike(&mut group);
        let mut a = Motion { velocity: vec3(0.0, -10.0, 0.0), spin: Vec3::ZERO };
        let mut b = Motion::default();
        group[hit].solve(&mut a, &mut b, true);
        assert!(a.velocity.y > -10.0);
        b.velocity.y
    }

    #[test]
    fn two_that_touch_without_friction_beside_a_contact_with_the_ground_push_only_the_first() {
        let (ground, apart, close) = (contact(None, RUBS), contact(Some(1), TOO_FAR_TO_RUB), contact(Some(1), RUBS));
        let speed = speed_of_the_second_when_hit_in;
        assert_eq!(speed(vec![ground.clone(), apart.clone()], 1), 0.0);
        assert!(speed(vec![apart.clone(), ground.clone()], 0) < 0.0, "the first decides");
        assert!(speed(vec![ground, apart, close], 1) < 0.0, "two that rub are seen");
    }
}

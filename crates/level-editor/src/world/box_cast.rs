use sf_physics::math::{Transform, Vec3, vec3};
use sf_physics::{Capsule, Form};

use super::{Outside, World};
use crate::scene::Thing;

type Flat = [f32; 2];

struct Shadow {
    middle: Flat,
    sides: Vec<Flat>,
    radius: f32,
    furthest: f32,
}

fn dot([a, b]: Flat, [c, d]: Flat) -> f32 {
    a * c + b * d
}

fn minus([a, b]: Flat, [c, d]: Flat) -> Flat {
    [a - c, b - d]
}

fn length(own: Flat) -> f32 {
    dot(own, own).sqrt()
}

fn distance_to_a_line(point: Flat, [from, to]: [Flat; 2]) -> f32 {
    let (along, away) = (minus(to, from), minus(point, from));
    let squared = dot(along, along);
    let share = if squared > 0.0 { (dot(away, along) / squared).clamp(0.0, 1.0) } else { 0.0 };
    length(minus(away, along.map(|part| part * share)))
}

struct Plane {
    across: Vec3,
    up: Vec3,
    ahead: Vec3,
}

impl Plane {
    fn behind(ahead: Vec3) -> Self {
        let aside = if ahead.y.abs() > 0.9 { vec3(0.0, 0.0, 1.0) } else { vec3(0.0, 1.0, 0.0) };
        let across = aside.cross(ahead);
        let across = across * (1.0 / across.magnitude());
        Self { across, up: ahead.cross(across), ahead }
    }

    fn flat(&self, own: Vec3) -> Flat {
        [own.dot(self.across), own.dot(self.up)]
    }

    fn shadow(&self, place: &Transform, sides: &[Vec3], radius: f32) -> Shadow {
        let turned: Vec<_> = sides.iter().map(|side| place.rotation.rotate(*side)).collect();
        let reach: f32 = turned.iter().map(|side| side.dot(self.ahead).abs()).sum();
        Shadow {
            middle: self.flat(place.position),
            sides: turned.into_iter().map(|side| self.flat(side)).collect(),
            radius,
            furthest: place.position.dot(self.ahead) + reach + radius,
        }
    }

    fn of_a_box(&self, place: &Transform, half: Vec3) -> Shadow {
        self.shadow(place, &[vec3(half.x, 0.0, 0.0), vec3(0.0, half.y, 0.0), vec3(0.0, 0.0, half.z)], 0.0)
    }
}

impl Shadow {
    fn corners(&self) -> Vec<Flat> {
        self.sides.iter().fold(vec![self.middle], |corners, side| {
            let both = |[x, y]: Flat| [[x + side[0], y + side[1]], [x - side[0], y - side[1]]];
            corners.into_iter().flat_map(both).collect()
        })
    }

    fn lies_over(&self, other: &Self) -> bool {
        let away = minus(other.middle, self.middle);
        let sides = || self.sides.iter().chain(&other.sides);
        let is_apart = |[x, y]: Flat| {
            let normal = [-y, x];
            let reach: f32 = sides().map(|side| dot(*side, normal).abs()).sum();
            dot(away, normal).abs() > reach
        };
        !sides().any(|side| is_apart(*side)) || self.distance_to(other) <= self.radius + other.radius
    }

    fn distance_to(&self, other: &Self) -> f32 {
        let between = |one: &Self, other: &Self| {
            let lines = other.corners();
            let nearest = |point: Flat| {
                let pairs = lines.iter().flat_map(|from| lines.iter().map(move |to| [*from, *to]));
                pairs.map(|line| distance_to_a_line(point, line)).fold(f32::INFINITY, f32::min)
            };
            one.corners().into_iter().map(nearest).fold(f32::INFINITY, f32::min)
        };
        between(self, other).min(between(other, self))
    }
}

impl<O: Outside> World<O> {
    pub(super) fn met_by_a_box(&self, center: Vec3, half: Vec3, direction: Vec3) -> Vec<Thing> {
        let plane = Plane::behind(direction);
        let start = plane.of_a_box(&Transform { position: center, ..Transform::IDENTITY }, half);
        let behind = center.dot(direction) * 2.0 - start.furthest;
        let met = self.colliders().filter(|(_, form, place)| {
            let shadow = match form {
                Form::Box { half } => plane.of_a_box(place, *half),
                Form::Sphere { radius } => plane.shadow(place, &[], *radius),
                Form::Capsule(Capsule { radius, half_height }) => {
                    plane.shadow(place, &[vec3(*half_height, 0.0, 0.0)], *radius)
                }
                Form::Hull(_) => return false,
            };
            shadow.furthest >= behind && start.lies_over(&shadow)
        });
        met.map(|(thing, ..)| thing).collect()
    }
}

use crate::manifold::Contact;
use crate::math::{Transform, Vec3};

const SAME_NORMAL: f32 = 0.999;
const ANCHOR_SLIP: f32 = 0.025;
const TOUCHING: f32 = 0.04;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Combine {
    #[default]
    Average,
    Minimum,
    Multiply,
    Maximum,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Surface {
    pub static_friction: f32,
    pub dynamic_friction: f32,
    pub bounce: f32,
    pub friction_combine: Combine,
    pub bounce_combine: Combine,
}

impl Combine {
    fn of(self, a: f32, b: f32) -> f32 {
        match self {
            Self::Average => f32::midpoint(a, b),
            Self::Minimum => a.min(b),
            Self::Multiply => a * b,
            Self::Maximum => a.max(b),
        }
    }
}

impl Surface {
    #[must_use]
    pub fn with(self, other: Self) -> Self {
        let friction_combine = self.friction_combine.max(other.friction_combine);
        let bounce_combine = self.bounce_combine.max(other.bounce_combine);
        Self {
            static_friction: friction_combine.of(self.static_friction, other.static_friction),
            dynamic_friction: friction_combine.of(self.dynamic_friction, other.dynamic_friction),
            bounce: bounce_combine.of(self.bounce, other.bounce),
            friction_combine,
            bounce_combine,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Anchor {
    pub on_a: Vec3,
    pub on_b: Vec3,
}

#[derive(Clone, Debug)]
pub struct Patch {
    pub normals: [Vec3; 2],
    pub anchors: Vec<Anchor>,
    pub broken: bool,
}

/// A bug of the engine: four contacts solved at once hold on to the anchors of an old patch even when their normal has
/// turned away from it.
#[derive(Clone, Debug)]
pub struct Matched {
    alone: Patch,
    turned_away: Option<Patch>,
}

impl Matched {
    pub fn patch(&self, four_at_once: bool) -> &Patch {
        self.turned_away.as_ref().filter(|_| four_at_once).unwrap_or(&self.alone)
    }
}

pub fn matched(old: Option<&Patch>, contacts: &[Contact], [a, b]: [&Transform; 2]) -> Matched {
    let normal = contacts[0].normal;
    let old = old.filter(|patch| !patch.broken && !patch.anchors.is_empty() && still_fits(patch, a, b));
    let is_same = |patch: &&Patch| normal.dot(a.rotation.rotate(patch.normals[0])) >= SAME_NORMAL;
    let (kept, turned_away) = (old.filter(is_same), old.filter(|patch| !is_same(patch)));
    let normals = [a.rotation.rotate_inverse(normal), b.rotation.rotate_inverse(normal)];
    let mut patch = kept.cloned().unwrap_or(Patch { normals, anchors: vec![], broken: false });
    grow(&mut patch, contacts, a, b);
    Matched { alone: patch, turned_away: turned_away.cloned() }
}

fn still_fits(patch: &Patch, a: &Transform, b: &Transform) -> bool {
    let b_to_a = Transform {
        position: a.rotation.rotate_inverse(b.position - a.position),
        rotation: a.rotation.conjugate() * b.rotation,
    };
    let [normal_a, normal_b] = patch.normals;
    normal_a.dot(b_to_a.rotation.rotate(normal_b)) > SAME_NORMAL
        && patch
            .anchors
            .iter()
            .all(|anchor| (anchor.on_a - b_to_a.point(anchor.on_b)).dot(normal_a).abs() < ANCHOR_SLIP)
}

fn grow(patch: &mut Patch, contacts: &[Contact], a: &Transform, b: &Transform) {
    if patch.anchors.len() == 2 {
        return;
    }
    let mut places: Vec<Vec3> = patch.anchors.iter().map(|anchor| a.point(anchor.on_a)).collect();
    let mut apart = 0.0;
    for contact in contacts.iter().filter(|contact| contact.separation < TOUCHING) {
        let away = |from: Vec3| (contact.point - from).magnitude_squared();
        match places[..] {
            [] => places.push(contact.point),
            [first] => {
                apart = away(first);
                if apart > ANCHOR_SLIP * ANCHOR_SLIP {
                    places.push(contact.point);
                }
            }
            [first, second, ..] => {
                let (from_first, from_second) = (away(first), away(second));
                if from_first > from_second {
                    if from_first > apart {
                        (places[1], apart) = (contact.point, from_first);
                    }
                } else if from_second > apart {
                    (places[0], apart) = (contact.point, from_second);
                }
            }
        }
    }
    for place in &places[patch.anchors.len()..] {
        patch.anchors.push(Anchor { on_a: into(a, *place), on_b: into(b, *place) });
    }
}

fn into(frame: &Transform, place: Vec3) -> Vec3 {
    frame.rotation.rotate_inverse(place - frame.position)
}

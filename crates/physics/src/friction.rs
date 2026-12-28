use crate::manifold::Contact;
use crate::math::{Transform, Vec3};
use crate::merge::Point;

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
    pub surface: Surface,
    pub anchors: Vec<Anchor>,
    pub broken: bool,
}

#[derive(Clone, Debug)]
pub struct Held {
    pub points: Vec<Contact>,
    pub patch: Patch,
}

/// A bug of the engine: of four constraints solved at once it drops the patches that nothing touches any more from the
/// lists of points but not from the patches, so points hold on to the anchors of the wrong patch.
pub fn held(old: &[Patch], points: &[Point], [a, b]: [&Transform; 2], four_at_once: bool) -> Vec<Held> {
    let mut patches: Vec<Held> = old
        .iter()
        .filter(|patch| !patch.broken && !patch.anchors.is_empty() && still_fits(patch, a, b))
        .map(|patch| Held { points: vec![], patch: patch.clone() })
        .collect();
    let mut normals: Vec<Vec3> = patches.iter().map(|held| a.rotation.rotate(held.patch.normals[0])).collect();
    for stretch in stretches(points) {
        let normal = stretch[0].contact.normal;
        let surface = stretch[0].surface();
        let fits =
            |index: &usize| normal.dot(normals[*index]) >= SAME_NORMAL && patches[*index].patch.surface == surface;
        let index = (0..patches.len()).find(fits).unwrap_or(patches.len());
        if index == patches.len() {
            let own = [a.rotation.rotate_inverse(normal), b.rotation.rotate_inverse(normal)];
            let patch = Patch { normals: own, surface, anchors: vec![], broken: false };
            patches.push(Held { points: vec![], patch });
            normals.push(normal);
        }
        patches[index].points.splice(0..0, stretch.iter().map(|point| point.contact));
    }
    for Held { points, patch } in &mut patches {
        grow(patch, points, a, b);
    }
    if !four_at_once {
        patches.retain(|held| !held.points.is_empty());
        return patches;
    }
    let (lists, patches): (Vec<_>, Vec<_>) = patches.into_iter().map(|held| (held.points, held.patch)).unzip();
    let touched = lists.into_iter().filter(|points| !points.is_empty());
    touched.zip(patches).map(|(points, patch)| Held { points, patch }).collect()
}

fn stretches(points: &[Point]) -> Vec<&[Point]> {
    let mut found = Vec::new();
    let mut rest = points;
    while let Some(first) = rest.first() {
        let is_same = |point: &&Point| {
            point.surface() == first.surface() && point.contact.normal.dot(first.contact.normal) >= SAME_NORMAL
        };
        let (stretch, others) = rest.split_at(rest.iter().take_while(is_same).count().max(1));
        found.push(stretch);
        rest = others;
    }
    found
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

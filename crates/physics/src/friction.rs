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

#[derive(Clone, Copy, Debug, Default)]
pub struct Anchors([Option<Anchor>; 2]);

impl Anchors {
    pub fn iter(&self) -> impl Iterator<Item = &Anchor> {
        self.0.iter().flatten()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Patch {
    pub normals: [Vec3; 2],
    pub surface: Surface,
    pub anchors: Anchors,
    pub broken: bool,
}

#[derive(Clone, Debug)]
pub struct Held {
    normal: Vec3,
    pub points: Vec<Contact>,
    pub surface: Surface,
    pub patch: Patch,
}

/// A bug of the engine: of four constraints solved at once it drops the patches that nothing touches any more from the
/// lists of points but not from the patches, so points hold on to the anchors of the wrong patch. How well they hold still
/// comes from the points.
pub fn held(old: &[Patch], points: &[Point], [a, b]: [&Transform; 2], four_at_once: bool) -> Vec<Held> {
    let mut patches: Vec<Held> = Vec::with_capacity(old.len() + 1);
    for patch in old {
        if !patch.broken && patch.anchors.0[0].is_some() && still_fits(patch, a, b) {
            let normal = a.rotation.rotate(patch.normals[0]);
            patches.push(Held { normal, points: vec![], surface: patch.surface, patch: *patch });
        }
    }
    let mut rest = points;
    while let Some(stretch) = first_stretch(&mut rest) {
        let normal = stretch[0].contact.normal;
        let surface = stretch[0].surface();
        let fits = |held: &Held| normal.dot(held.normal) >= SAME_NORMAL && held.patch.surface == surface;
        let index = patches.iter().position(fits).unwrap_or(patches.len());
        if index == patches.len() {
            let own = [a.rotation.rotate_inverse(normal), b.rotation.rotate_inverse(normal)];
            let patch = Patch { normals: own, surface, anchors: Anchors::default(), broken: false };
            patches.push(Held { normal, points: vec![], surface, patch });
        }
        patches[index].points.splice(0..0, stretch.iter().map(|point| point.contact));
    }
    for Held { points, patch, .. } in &mut patches {
        grow(patch, points, a, b);
    }
    if !four_at_once {
        patches.retain(|held| !held.points.is_empty());
        return patches;
    }
    let mut kept = 0;
    for index in 0..patches.len() {
        if !patches[index].points.is_empty() {
            patches[kept].points = std::mem::take(&mut patches[index].points);
            patches[kept].surface = patches[index].surface;
            kept += 1;
        }
    }
    patches.truncate(kept);
    patches
}

fn first_stretch<'a>(points: &mut &'a [Point]) -> Option<&'a [Point]> {
    let first = points.first()?;
    let is_same = |point: &&Point| {
        point.surface() == first.surface() && point.contact.normal.dot(first.contact.normal) >= SAME_NORMAL
    };
    let (stretch, others) = points.split_at(points.iter().take_while(is_same).count().max(1));
    *points = others;
    Some(stretch)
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
    let known = patch.anchors.0.map(|anchor| anchor.map(|anchor| a.point(anchor.on_a)));
    if known[1].is_some() {
        return;
    }
    let mut places = known;
    let mut apart = 0.0;
    for contact in contacts.iter().filter(|contact| contact.separation < TOUCHING) {
        let away = |from: Vec3| (contact.point - from).magnitude_squared();
        match places {
            [None, _] => places[0] = Some(contact.point),
            [Some(first), None] => {
                apart = away(first);
                if apart > ANCHOR_SLIP * ANCHOR_SLIP {
                    places[1] = Some(contact.point);
                }
            }
            [Some(first), Some(second)] => {
                let (from_first, from_second) = (away(first), away(second));
                if from_first > from_second {
                    if from_first > apart {
                        (places[1], apart) = (Some(contact.point), from_first);
                    }
                } else if from_second > apart {
                    (places[0], apart) = (Some(contact.point), from_second);
                }
            }
        }
    }
    for ((anchor, place), known) in patch.anchors.0.iter_mut().zip(places).zip(known) {
        if known.is_none() {
            *anchor = place.map(|place| Anchor { on_a: into(a, place), on_b: into(b, place) });
        }
    }
}

fn into(frame: &Transform, place: Vec3) -> Vec3 {
    frame.rotation.rotate_inverse(place - frame.position)
}

#[cfg(test)]
mod tests {
    use super::{Combine, Patch, Surface, held};
    use crate::manifold::Contact;
    use crate::math::{Transform, Vec3, vec3};
    use crate::merge::Point;

    fn with_friction(friction: f32) -> Surface {
        Surface {
            static_friction: friction,
            dynamic_friction: friction,
            bounce: 0.0,
            friction_combine: Combine::Minimum,
            bounce_combine: Combine::Average,
        }
    }

    fn touches(normal: Vec3, surface: Surface, places: [Vec3; 2]) -> [Point; 2] {
        places.map(|point| Point { contact: Contact { point, normal, separation: 0.0 }, surfaces: [surface; 2] })
    }

    #[test]
    fn four_at_once_take_the_anchors_of_the_touch_before_but_keep_their_own_friction() {
        const UP: Vec3 = vec3(0.0, 1.0, 0.0);
        const TO_THE_SIDE: Vec3 = vec3(1.0, 0.0, 0.0);
        const FORWARD: Vec3 = vec3(0.0, 0.0, 1.0);
        let (rough, smooth) = (with_friction(0.6), with_friction(0.0));
        let frames = [&Transform::IDENTITY; 2];
        let on_the_ground = touches(UP, rough, [vec3(0.0, 0.0, 0.0), vec3(0.0, 0.0, 1.0)]);
        let at_the_wall = touches(TO_THE_SIDE, smooth, [vec3(1.0, 0.0, 0.0), vec3(1.0, 1.0, 0.0)]);
        let ended = held(&[], &touches(FORWARD, rough, [Vec3::ZERO, UP]), frames, false)[0].patch;
        let now = [on_the_ground, at_the_wall].concat();

        let own = |four_at_once: bool| -> Vec<(Vec3, f32, Vec3)> {
            let held = held(&[ended], &now, frames, four_at_once);
            let second_anchor = |patch: &Patch| patch.anchors.iter().nth(1).expect("two anchors").on_a;
            held.iter()
                .map(|held| (held.points[0].normal, held.surface.static_friction, second_anchor(&held.patch)))
                .collect()
        };
        assert_eq!(own(false), [(UP, 0.6, vec3(0.0, 0.0, 1.0)), (TO_THE_SIDE, 0.0, vec3(1.0, 1.0, 0.0))]);
        assert_eq!(own(true), [(UP, 0.6, UP), (TO_THE_SIDE, 0.0, vec3(0.0, 0.0, 1.0))]);
    }
}

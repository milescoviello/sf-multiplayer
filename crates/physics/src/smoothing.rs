use std::cmp::Reverse;
use std::collections::BTreeMap;

use crate::body::UNIT;
use crate::math::{Quat, Transform};
use crate::trig::{arc_cosine, sine};
use crate::unity::{Local, Object, stored_rotation};
use crate::{BodyId, Scene};

/// The engine smooths objects and never bodies. Scripts read the objects, so what they do in slow motion depends on it.
#[derive(Clone, Debug, Default)]
pub(crate) struct Smoothing {
    before: BTreeMap<BodyId, Option<Transform>>,
}

impl Smoothing {
    pub fn has(&self, body: BodyId) -> bool {
        self.before.contains_key(&body)
    }

    pub fn forget(&mut self, body: BodyId) {
        self.before.remove(&body);
    }
}

#[derive(Clone, Copy, Debug)]
pub enum Shown {
    BetweenSteps { share: f32 },
    WhereTheBodyIs,
}

impl Scene {
    pub fn smooth(&mut self, body: BodyId) {
        self.smoothing.before.entry(body).or_insert(None);
    }

    pub fn smooths(&self, body: BodyId) -> bool {
        self.smoothing.has(body)
    }

    pub fn smooth_every_object(&mut self) {
        for body in (0..self.bodies.len()).filter(|body| self.is_here(*body)).collect::<Vec<_>>() {
            self.smooth(body);
        }
    }

    pub fn stop_smoothing(&mut self) {
        self.smoothing.before.clear();
    }

    pub fn start_smoothing_over(&mut self, body: BodyId) {
        if let Some(before) = self.smoothing.before.get_mut(&body) {
            *before = None;
        }
    }

    pub(crate) fn note_where_everyone_was(&mut self) {
        for (body, before) in &mut self.smoothing.before {
            *before = Some(self.bodies[*body].pose());
        }
    }

    pub fn is_smoothing(&self) -> bool {
        !self.smoothing.before.is_empty()
    }

    /// An object that a script has placed is not shown between two steps, but the engine takes it back to its body.
    pub fn place_shown(&self, body: BodyId, shown: Shown) -> Option<Transform> {
        let before = self.smoothing.before.get(&body).filter(|_| !self.sleeps(body))?;
        let there = self.bodies[body].pose();
        match shown {
            Shown::BetweenSteps { share } => before.map(|before| between(&before, &there, share)),
            Shown::WhereTheBodyIs => Some(there),
        }
    }

    pub fn show_objects_between_steps(&mut self, share: f32) {
        for body in self.smoothed_from_the_leaves() {
            if let Some(there) = self.place_shown(body, Shown::BetweenSteps { share }) {
                let local = self.local_of(body, &there);
                self.stored_places.insert(body, local);
            }
        }
    }

    pub fn put_objects_back_to_their_bodies(&mut self) {
        for body in self.smoothed_from_the_leaves() {
            if self.sleeps(body) {
                continue;
            }
            match self.parent_where_it_is_shown(body) {
                Some(parent) => {
                    let local = parent.local(&self.bodies[body].pose(), UNIT);
                    self.stored_places.insert(body, local);
                }
                None => {
                    self.stored_places.remove(&body);
                }
            }
        }
    }

    /// The engine goes through its smoothed objects with the newest first, and what hangs from an object is newer. So each
    /// takes its place while its parent still has the one before, and then the parent carries it along.
    fn smoothed_from_the_leaves(&self) -> Vec<BodyId> {
        let mut bodies: Vec<BodyId> = self.smoothing.before.keys().copied().collect();
        bodies.sort_by_key(|body| Reverse(self.parents.get(body).map_or(0, Object::depth)));
        bodies
    }

    fn parent_where_it_is_shown(&self, body: BodyId) -> Option<Object> {
        let shown = self.stored_places.get(self.hangs_from.get(&body)?)?;
        let parent = self.parents.get(&body)?;
        Some(parent.standing_at(shown))
    }

    pub fn local_of(&self, body: BodyId, place: &Transform) -> Local {
        if let Some(parent) = self.parent_where_it_is_shown(body) {
            return parent.local(place, UNIT);
        }
        match self.parents.get(&body) {
            Some(parent) => parent.local(place, UNIT),
            None => Local { position: place.position, rotation: stored_rotation(place.rotation), scale: UNIT },
        }
    }

    pub fn local_of_the_object(&self, body: BodyId) -> Local {
        let stored = self.stored_places.get(&body).copied();
        stored.unwrap_or_else(|| self.local_of(body, &self.bodies[body].pose()))
    }

    pub fn place_of_the_object(&self, body: BodyId) -> Transform {
        let local = self.local_of_the_object(body);
        if let Some(parent) = self.parent_where_it_is_shown(body) {
            return parent.place_of_a_child(local);
        }
        self.parents.get(&body).map_or(Transform { rotation: local.rotation, position: local.position }, |parent| {
            parent.place_of_a_child(local)
        })
    }
}

pub fn between(from: &Transform, to: &Transform, share: f32) -> Transform {
    Transform {
        position: from.position * (1.0 - share) + to.position * share,
        rotation: slerp(from.rotation, to.rotation, share),
    }
}

fn slerp(from: Quat, to: Quat, share: f32) -> Quat {
    const NEARLY_THE_SAME: f32 = 0.95;
    let along = from.x * to.x + from.y * to.y + from.z * to.z + from.w * to.w;
    let (to, along) = if along < 0.0 { (to * -1.0, -along) } else { (to, along) };
    if along >= NEARLY_THE_SAME {
        let turned = from + (to + from * -1.0) * share;
        let Quat { x, y, z, w } = turned;
        let length = turned.magnitude_squared().sqrt();
        return Quat { x: x / length, y: y / length, z: z / length, w: w / length };
    }
    let angle = arc_cosine(along);
    let shrink = 1.0 / sine(angle);
    let (of_from, of_to) = (sine((1.0 - share) * angle), sine(angle * share));
    let part = |from: f32, to: f32| (from * of_from + to * of_to) * shrink;
    Quat { x: part(from.x, to.x), y: part(from.y, to.y), z: part(from.z, to.z), w: part(from.w, to.w) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::vec3;

    #[test]
    fn a_wide_turn_goes_along_the_arc_and_never_the_long_way() {
        let half = |degrees: f32| (degrees / 2.0).to_radians().sin_cos();
        let turned = |degrees: f32| Quat { x: half(degrees).0, y: 0.0, z: 0.0, w: half(degrees).1 };
        let at = |degrees: f32| Transform { position: vec3(0.0, degrees, 0.0), rotation: turned(degrees) };
        for to in [at(120.0), Transform { rotation: turned(120.0) * -1.0, ..at(120.0) }] {
            let found = between(&at(0.0), &to, 0.25);
            assert_eq!(found.position, vec3(0.0, 30.0, 0.0));
            assert!((found.rotation.x - half(30.0).0).abs() < 1e-6, "{found:?}");
        }
    }
}

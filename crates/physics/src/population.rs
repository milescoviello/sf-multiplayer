use crate::body::Body;
use crate::casts::{Hit, ray};
use crate::groups::Hold;
use crate::joint::Joint;
use crate::math::{Transform, Vec3};
use crate::scene::{BodyId, Scene, Shape};

pub type ShapeId = usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct JointId(usize);

impl Scene {
    pub fn add(&mut self, body: Body) -> BodyId {
        let id = self.body_ids.take();
        self.gone_bodies.remove(&id);
        self.groups.add_body(id);
        fill(&mut self.bodies, id, body);
        id
    }

    pub fn add_shape(&mut self, shape: Shape) -> ShapeId {
        let id = self.shape_ids.take();
        self.gone_shapes.remove(&id);
        self.new_shapes.push(id);
        fill(&mut self.shapes, id, shape);
        id
    }

    pub fn add_joint(&mut self, joint: Joint) -> JointId {
        if let ([Some(a), Some(b)], false) = (joint.bodies, joint.bodies_collide) {
            for key in self.pairs_between(a, b) {
                self.end_a_pair(key);
            }
        }
        self.pass_by_the_world(&joint);
        let id = self.new_link(joint.bodies);
        self.joint_ids.push(id);
        self.joints.push(joint);
        id
    }

    /// Unity makes a joint to the world first and hands it to the other body afterwards. The group of a body that was
    /// there before loses the link to the world in the same step, and that turns its lists round.
    fn pass_by_the_world(&mut self, joint: &Joint) {
        if let [Some(body), Some(_)] = joint.bodies
            && self.groups.of(body).is_some()
        {
            let to_the_world = self.new_link([Some(body), None]);
            self.lost.push(Hold::Joint(to_the_world));
        }
    }

    fn new_link(&mut self, bodies: [Option<BodyId>; 2]) -> JointId {
        self.joints_made += 1;
        let id = JointId(self.joints_made);
        self.new_links.push((id, bodies));
        id
    }

    pub fn pull_on(&self, id: JointId) -> f32 {
        self.pulls.get(&id).copied().unwrap_or_default()
    }

    pub fn joint(&self, id: JointId) -> Option<&Joint> {
        self.joint_ids.iter().position(|known| *known == id).map(|index| &self.joints[index])
    }

    pub fn nearest_on_a_ray(
        &self,
        from: Vec3,
        along: Vec3,
        reach: f32,
        counts: impl Fn(&Shape) -> bool,
    ) -> Option<(ShapeId, Hit)> {
        self.nearest(|shape, place| if counts(shape) { ray(&shape.form, place, from, along, reach) } else { None })
    }

    pub fn nearest(&self, cast: impl Fn(&Shape, &Transform) -> Option<Hit>) -> Option<(ShapeId, Hit)> {
        let here = self.shapes.iter().enumerate().filter(|(id, _)| !self.gone_shapes.contains(id));
        let hits = here.filter_map(|(id, shape)| {
            let place = shape.body.map_or(shape.place, |body| self.bodies[body].pose().child(&shape.place));
            Some((id, cast(shape, &place)?))
        });
        hits.min_by(|(_, one), (_, other)| one.distance.total_cmp(&other.distance))
    }

    pub fn change_layer(&mut self, body: BodyId, layer: u8) {
        let own: Vec<ShapeId> = (0..self.shapes.len()).filter(|shape| self.shapes[*shape].body == Some(body)).collect();
        for id in own {
            let shape = Shape { layer, ..self.shapes[id].clone() };
            self.remove_shape(id);
            self.add_shape(shape);
        }
    }

    pub fn is_here(&self, body: BodyId) -> bool {
        body < self.bodies.len() && !self.gone_bodies.contains(&body)
    }

    pub fn remove(&mut self, body: BodyId) {
        if !self.is_here(body) {
            return;
        }
        let held = self.joints.iter().zip(&self.joint_ids).filter(|(joint, _)| joint.bodies.contains(&Some(body)));
        for joint in held.map(|(_, id)| *id).collect::<Vec<_>>() {
            self.remove_joint(joint);
        }
        for shape in (0..self.shapes.len()).filter(|shape| self.shapes[*shape].body == Some(body)).collect::<Vec<_>>() {
            self.remove_shape(shape);
        }
        self.parents.remove(&body);
        self.stored_places.remove(&body);
        self.gone_bodies.insert(body);
        self.leaving_bodies.push(body);
    }

    pub fn remove_joint(&mut self, id: JointId) {
        let Some(index) = self.joint_ids.iter().position(|known| *known == id) else { return };
        self.joint_ids.remove(index);
        let joint = self.joints.remove(index);
        self.lost.push(Hold::Joint(id));
        for body in joint.bodies.into_iter().flatten() {
            let sleep = &mut self.bodies[body].sleep;
            if sleep.asleep {
                sleep.disturb();
            }
        }
        if let ([Some(a), Some(b)], false) = (joint.bodies, joint.bodies_collide) {
            self.met_early.extend(self.sweep.pairs_of(|shape| self.shapes[shape].body, [a, b]));
        }
    }

    /// The engine filters the pairs of a body anew when it is held or let go: first those where it is the newer one.
    pub fn set_kinematic(&mut self, body: BodyId, on: bool) {
        if self.bodies[body].is_kinematic == on {
            return;
        }
        let is_own = |shape: usize| self.shapes[shape].body == Some(body);
        let has_it = |key: &(usize, usize)| is_own(key.0) || is_own(key.1);
        let ended: Vec<(usize, usize)> = self.pairs.keys().filter(|key| has_it(key)).copied().collect();
        let mut freed: Vec<(usize, usize)> = self.held_pairs.extract_if(.., |key| has_it(key)).collect();
        freed.sort_by_key(|key| is_own(key.0.min(key.1)));
        for key in &ended {
            let moved_before = [key.0, key.1].into_iter().find_map(|shape| self.movable(shape));
            self.uncounted.extend(moved_before.map(|other| ((key.0.min(key.1), key.0.max(key.1)), other)));
            self.end_a_pair(*key);
        }
        let changed = &mut self.bodies[body];
        changed.is_kinematic = on;
        (changed.velocity, changed.spin) = (Vec3::ZERO, Vec3::ZERO);
        changed.sleep.asleep = false;
        changed.sleep.disturb();
        self.met_early.extend(ended.into_iter().chain(freed).map(|(a, b)| (a.min(b), a.max(b))));
    }

    fn pairs_between(&self, a: BodyId, b: BodyId) -> Vec<(usize, usize)> {
        let owners = |(one, other): &(usize, usize)| [self.shapes[*one].body, self.shapes[*other].body];
        let is_between =
            |key: &&(usize, usize)| matches!(owners(key), [Some(x), Some(y)] if [x, y] == [a, b] || [x, y] == [b, a]);
        self.pairs.keys().filter(is_between).copied().collect()
    }

    pub fn remove_shape(&mut self, shape: ShapeId) {
        if !self.gone_shapes.insert(shape) {
            return;
        }
        self.held_pairs.retain(|key| key.0 != shape && key.1 != shape);
        let mut lost: Vec<(u64, (usize, usize))> = self
            .pairs
            .iter()
            .filter(|(key, _)| key.0 == shape || key.1 == shape)
            .map(|(key, pair)| (pair.born, *key))
            .collect();
        lost.sort_unstable();
        for (_, key) in lost.into_iter().rev() {
            self.end_a_pair(key);
        }
        if let Some(place) = self.new_shapes.iter().position(|new| *new == shape) {
            self.new_shapes.remove(place);
        } else {
            self.sweep.remove(shape);
        }
        self.shapes[shape].body = None;
        self.leaving_shapes.push(shape);
    }

    fn end_a_pair(&mut self, key: (usize, usize)) {
        let Some(pair) = self.pairs.remove(&key) else { return };
        self.pair_ids.give_back(pair.id);
        if pair.contacts.is_empty() {
            return;
        }
        self.lost.push(Hold::Touch(key));
        for body in [self.movable(key.0), self.movable(key.1)].into_iter().flatten() {
            self.bodies[body].sleep.disturb();
        }
    }

    pub(crate) fn free_what_left(&mut self) {
        for body in std::mem::take(&mut self.leaving_bodies) {
            self.body_ids.give_back(body);
        }
        for shape in std::mem::take(&mut self.leaving_shapes) {
            self.shape_ids.give_back(shape);
        }
    }
}

fn fill<T>(all: &mut Vec<T>, place: usize, new: T) {
    if place < all.len() {
        all[place] = new;
    } else {
        all.push(new);
    }
}

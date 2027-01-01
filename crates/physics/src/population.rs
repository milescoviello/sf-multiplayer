use crate::body::Body;
use crate::casts::Hit;
use crate::groups::{Hold, Ids};
use crate::holding::Early;
use crate::joint::Joint;
use crate::math::{Transform, Vec3};
use crate::queries::Cast;
use crate::scene::{BodyId, Form, Pair, Scene, Shape};

pub type ShapeId = usize;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct JointId(pub(crate) usize);

/// A body that comes later takes the number of one that is gone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BodyReference {
    body: BodyId,
    made_as: usize,
}

impl Scene {
    pub fn count_bodies_elsewhere(&mut self, count: usize) {
        self.bodies_elsewhere = count;
        self.groups.add_bodies_elsewhere(count);
        self.shape_ids.use_up_freed(count);
    }

    pub fn count_bodies_elsewhere_behind(&mut self, gone: usize, count: usize) {
        self.bodies_elsewhere = count;
        self.groups.add_bodies_elsewhere_behind(gone, count);
    }

    pub fn number_from_zero(&mut self) {
        self.numbers = Ids::default();
    }

    /// Unity makes a collider before the body it belongs to, and until then the engine numbers it as a fixed one.
    pub fn number_the_bodies_elsewhere(&mut self) {
        for _ in 0..self.bodies_elsewhere {
            let passing = self.numbers.take();
            self.numbers.take();
            self.leaving_numbers.push(passing);
        }
    }

    pub fn hold_the_bodies_elsewhere(&mut self) {
        self.are_held_elsewhere = true;
    }

    pub fn collide_continuously(&mut self, body: BodyId) {
        self.reach.continuous.insert(body);
    }

    pub fn take_a_number(&mut self) -> usize {
        self.numbers.take()
    }

    /// The engine frees the place of a body only in the next step, also when the body is gone before that.
    pub fn number_of_a_passing_body(&mut self) -> usize {
        self.groups.take_a_place_until_the_next_step();
        self.take_a_number()
    }

    pub fn give_numbers_back(&mut self, numbers: impl IntoIterator<Item = usize>) {
        self.leaving_numbers.extend(numbers);
    }

    pub fn put_the_numbers_off(&mut self, shapes: impl DoubleEndedIterator<Item = ShapeId>) {
        for number in shapes.rev().filter_map(|shape| self.fixed_numbers.remove(&shape)) {
            self.numbers.give_back_or_count_back(number);
        }
    }

    pub fn number_the_fixed(&mut self, shapes: impl Iterator<Item = ShapeId>) {
        for shape in shapes.filter(|shape| self.shapes[*shape].body.is_none()) {
            self.fixed_numbers.insert(shape, self.numbers.take());
        }
    }

    pub fn made_as(&self, body: BodyId) -> usize {
        self.made_as[body]
    }

    pub fn reference_to(&self, body: BodyId) -> BodyReference {
        BodyReference { body, made_as: self.made_as[body] }
    }

    pub fn referred(&self, to: BodyReference) -> Option<BodyId> {
        (self.is_here(to.body) && self.made_as[to.body] == to.made_as).then_some(to.body)
    }

    pub fn add(&mut self, body: Body) -> BodyId {
        let id = self.body_ids.take();
        fill(&mut self.are_bodies_here, id, true);
        self.groups.add_body(id);
        fill(&mut self.bodies, id, body);
        fill(&mut self.shapes_of_bodies, id, vec![]);
        let number = Some(self.numbers.take());
        fill(&mut self.body_numbers, id, number);
        self.bodies_made += 1;
        fill(&mut self.made_as, id, self.bodies_made);
        if !self.bodies[id].sleep.asleep {
            self.queries.active.push(id);
        }
        id
    }

    pub fn add_shape(&mut self, shape: Shape) -> ShapeId {
        let id = self.shape_ids.take();
        fill(&mut self.are_shapes_here, id, true);
        self.shapes_made += 1;
        fill(&mut self.shapes_made_as, id, self.shapes_made);
        self.new_shapes.push(id);
        match shape.body {
            Some(body) => self.shapes_of_bodies[body].push(id),
            None => drop(self.fixed_numbers.insert(id, self.numbers.take())),
        }
        fill(&mut self.shapes, id, shape);
        self.reach.forget(id);
        self.index_a_shape(id);
        if self.shapes[id].body.is_some() {
            self.shape_was_placed(id);
        }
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
        self.lists.add_joint(joint.bodies, id);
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
        self.pulls.iter().find(|(joint, _)| *joint == id).map_or(0.0, |(_, pull)| *pull)
    }

    pub fn joint(&self, id: JointId) -> Option<&Joint> {
        self.joint_ids.iter().position(|known| *known == id).map(|index| &self.joints[index])
    }

    pub fn nearest_on_a_ray(
        &mut self,
        from: Vec3,
        along: Vec3,
        reach: f32,
        counts: impl Fn(&Shape) -> bool,
    ) -> Option<(ShapeId, Hit)> {
        let length = along.magnitude();
        self.nearest(&Cast { from, along: along.map(|part| part / length), reach, radius: 0.0 }, counts)
    }

    /// The engine forgets what touched the ground when the ground itself is moved.
    pub fn move_shape(&mut self, shape: ShapeId, place: Transform) {
        self.shapes[shape].place = place;
        self.shape_was_placed(shape);
        if self.shapes[shape].body.is_none() {
            for (_, pair) in self.pairs.iter_mut().filter(|(key, _)| key.0 == shape || key.1 == shape) {
                pair.forget();
            }
        }
    }

    pub fn reshape(&mut self, shape: ShapeId, new: Shape) {
        self.shapes[shape] = new;
        self.reach.forget(shape);
        self.shape_was_placed(shape);
    }

    pub fn resize_shape(&mut self, shape: ShapeId, form: Form) {
        self.shapes[shape].form = form;
        self.reach.forget(shape);
        let held = self.shapes[shape].body.filter(|body| self.bodies[*body].is_kinematic);
        if let Some(body) = held.filter(|_| !self.shapes[shape].is_trigger) {
            self.wake_the_held(body);
        }
    }

    /// Unity filters the pairs of a shape again whenever a script writes its layer, also when it stays the same. Pairs of
    /// held bodies that were filtered so get their numbers first when the bodies are let go.
    pub fn set_layer(&mut self, shape: ShapeId, layer: u8) {
        for key in self.listed_with(shape) {
            if !self.pairs.contains_key(&self.moving_first(key)) {
                let turn = self.filtered_first.len();
                self.filtered_first.entry(key).or_insert(turn);
            }
        }
        if self.shapes[shape].layer == layer {
            return;
        }
        self.shapes[shape].layer = layer;
        let near = self.sweep.pairs_with(shape);
        let minded = self.minded(&near);
        let known: Vec<(usize, usize)> =
            self.pairs.keys().filter(|key| key.0 == shape || key.1 == shape).copied().collect();
        for key in known.iter().filter(|key| !minded.contains(key)) {
            self.part(*key);
            self.met_early.push(Early { was_a_pair: true, ..Early::new(*key) });
        }
        for key in minded.into_iter().filter(|key| !known.contains(key)) {
            if !self.met_early.iter().any(|early| self.moving_first(early.key) == key) {
                self.met_early.push(Early::new(key));
            }
        }
    }

    pub fn shapes_of(&self, body: BodyId) -> &[ShapeId] {
        &self.shapes_of_bodies[body]
    }

    /// What Unity tells about a hit is the object with the body, also when another object holds the collider.
    pub fn layer_of_the_object_hit(&self, shape: ShapeId) -> u8 {
        let Shape { body, layer, .. } = self.shapes[shape];
        body.map_or(layer, |body| self.bodies[body].layer)
    }

    pub fn shapes_here(&self) -> impl Iterator<Item = (&Shape, Transform)> {
        let here = self.shapes.iter().zip(&self.are_shapes_here).filter(|(_, is_here)| **is_here);
        here.map(|(shape, _)| {
            let place = shape.body.map_or(shape.place, |body| self.bodies[body].pose().child(&shape.place));
            (shape, place)
        })
    }

    pub fn is_here(&self, body: BodyId) -> bool {
        self.are_bodies_here.get(body).is_some_and(|is_here| *is_here)
    }

    pub fn remove(&mut self, body: BodyId) {
        if !self.is_here(body) {
            return;
        }
        for shape in self.shapes_of(body).to_vec() {
            self.remove_shape(shape);
        }
        let held = self.joints.iter().zip(&self.joint_ids).filter(|(joint, _)| joint.bodies.contains(&Some(body)));
        for joint in held.map(|(_, id)| *id).collect::<Vec<_>>() {
            self.remove_joint(joint);
        }
        self.parents.remove(&body);
        self.hangs_from.retain(|own, above| *own != body && *above != body);
        self.stored_places.remove(&body);
        self.smoothing.forget(body);
        self.reach.continuous.remove(&body);
        self.targets.remove(&body);
        self.settling.remove(&body);
        self.led_by_their_objects.remove(&body);
        self.are_bodies_here[body] = false;
        if let Some(place) = self.queries.active.iter().position(|active| *active == body) {
            self.queries.active.swap_remove(place);
        }
        self.leaving_bodies.push(body);
        self.leaving_numbers.extend(self.body_numbers[body].take());
    }

    pub fn remove_joint(&mut self, id: JointId) {
        let Some(index) = self.joint_ids.iter().position(|known| *known == id) else { return };
        self.joint_ids.remove(index);
        let joint = self.joints.remove(index);
        self.lists.remove_joint(joint.bodies, id);
        self.lost.push(Hold::Joint(id));
        for body in joint.bodies.into_iter().flatten() {
            let sleep = &mut self.bodies[body].sleep;
            if sleep.asleep {
                sleep.disturb();
            }
        }
        if let ([Some(a), Some(b)], false) = (joint.bodies, joint.bodies_collide) {
            let near = self.sweep.pairs_of(|shape| self.shapes[shape].body, [a, b]);
            self.met_early.extend(near.into_iter().map(Early::new));
        }
    }

    fn pairs_between(&self, a: BodyId, b: BodyId) -> Vec<(usize, usize)> {
        let owners = |(one, other): &(usize, usize)| [self.shapes[*one].body, self.shapes[*other].body];
        let is_between =
            |key: &&(usize, usize)| matches!(owners(key), [Some(x), Some(y)] if [x, y] == [a, b] || [x, y] == [b, a]);
        self.pairs.keys().filter(is_between).copied().collect()
    }

    pub fn remove_shape(&mut self, shape: ShapeId) {
        if !std::mem::take(&mut self.are_shapes_here[shape]) {
            return;
        }
        for key in self.listed_with(shape).into_iter().rev() {
            self.end_an_early_one(|early| [key, (key.1, key.0)].contains(&early.key));
            self.end_a_pair(self.moving_first(key));
        }
        while self.end_an_early_one(|early| early.key.0 == shape || early.key.1 == shape) {}
        if let Some(place) = self.new_shapes.iter().position(|new| *new == shape) {
            self.new_shapes.remove(place);
            self.shape_ids.give_back(shape);
        } else {
            self.sweep.remove(shape);
            self.leaving_shapes.push(shape);
        }
        self.drop_a_shape(shape);
        if let Some(body) = self.shapes[shape].body.take() {
            self.shapes_of_bodies[body].retain(|own| *own != shape);
        }
        self.leaving_numbers.extend(self.fixed_numbers.remove(&shape));
    }

    /// The engine keeps what it filters again in a set, and the last of it fills the gap of one that ends.
    fn end_an_early_one(&mut self, is_it: impl Fn(&Early) -> bool) -> bool {
        let Some(place) = self.met_early.iter().position(is_it) else { return false };
        let early = self.met_early.swap_remove(place);
        if let Some(id) = early.id {
            self.pair_ids.give_back(id);
        }
        if early.has_met_before {
            self.lost.push(Hold::Touch(self.moving_first(early.key)));
            self.disturb(early.key);
        }
        true
    }

    fn end_a_pair(&mut self, key: (usize, usize)) {
        self.unlist(key);
        self.part(key);
    }

    fn part(&mut self, key: (usize, usize)) {
        if let Some(pair) = self.pairs.remove(&key) {
            self.lasting.end(&key);
            if let Some(id) = pair.id {
                self.pair_ids.give_back(id);
            }
            self.let_go(key, &pair);
        }
    }

    pub(crate) fn let_go(&mut self, key: (usize, usize), pair: &Pair) {
        if pair.contacts.is_empty() && !pair.has_met_before {
            return;
        }
        self.lost.push(Hold::Touch(key));
        self.disturb(key);
    }

    pub(crate) fn disturb(&mut self, key: (usize, usize)) {
        for body in [self.movable(key.0), self.movable(key.1)].into_iter().flatten() {
            self.bodies[body].sleep.disturb();
        }
    }

    pub(crate) fn free_what_left(&mut self) {
        for number in std::mem::take(&mut self.leaving_numbers) {
            self.numbers.give_back_or_count_back(number);
        }
        for body in std::mem::take(&mut self.leaving_bodies) {
            self.body_ids.give_back(body);
        }
        self.leaving_shapes.sort_unstable();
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

use std::sync::Arc;

#[cfg(test)]
#[path = "../../game/tests/scripts/answers.rs"]
mod answers;
mod arrival;
mod awake_draws;
#[cfg(test)]
#[path = "../../game/tests/scripts/dice.rs"]
mod dice;
mod guest;
mod hierarchy;
mod level;
mod moment;
mod people;
mod picture_noise;
mod scripts;

pub use arrival::Cue;
pub use awake_draws::{count_the_draws_of_a_copy, draws_of_a_copy};
pub use guest::{map_info_of_an_animation, rounded_key, stand_up, turned_toward};
pub use level::{Frame, Happening, Level, Look, Luck, MapSound, Materials, State};
pub use moment::Moment;
pub use people::People;
pub use picture_noise::PictureNoise;
pub use scripts::{
    AnimationTarget, AnyInputEvent, CodeAnimation, CodeStateAnimation, Coroutines, CountDown, Hand,
    IceDestructionAudio, PhysicsAnimation, PlayMoveAnimations, PlayRandomClip, Played, Property, RigidWobble,
    ShrinkOverTime, Spin, Surroundings, Touch, Wobble, WobbleRotation, WobbleTrigger, Yield, fade_the_sound_of_lava,
    torque_into_the_velocity,
};

use hierarchy::{from_the_leaves, is_active, is_under, leaves_first};
use sf_maps::{
    Collider, Combine, ConstantForce, Joint, Motion, Node, NodeId, Part, PhysicsSettings, Shape, Tree, UnityRandom,
};
use sf_physics::cook::Convex;
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::unity::{self, Local, Object, Outline};
use sf_physics::{
    Balance, Body, BodyId, Drive, Form, Freedom, Give, Joint as Link, JointId, Locks, Push, Scene, Settings,
    Shape as Solid, ShapeId, Sleep, Surface, UNITY_TOP_SPIN,
};

/// The engine numbers bodies and shapes as they are made. Unity makes what it loads in the order of its file. What it
/// only switches on comes from the leaves of the tree up to its root: each body with its shapes, then the shapes without
/// a body. Each time it weighs a body it rounds its place, so how often it does that shows as well: the numbers are
/// measured in the game. A body that comes back goes on from the state it had.
#[derive(Clone, Copy, PartialEq)]
enum Making {
    Loaded,
    SwitchedOn,
}

impl Making {
    fn times_weighed_for_a_collider(self) -> usize {
        match self {
            Self::Loaded => 2,
            Self::SwitchedOn => 1,
        }
    }

    fn rounds_of_weighing_at_the_end(self) -> usize {
        match self {
            Self::Loaded => 0,
            Self::SwitchedOn => 4,
        }
    }

    fn in_order<'a, T>(
        self,
        nodes: &'a [Node],
        ranks: &[usize],
        is_here: impl Fn(usize) -> bool,
        wanted: impl Fn(&'a Part) -> Option<(i64, &'a T)>,
    ) -> Vec<(usize, &'a T)> {
        let parts = nodes.iter().enumerate().flat_map(|(node, own)| own.parts.iter().map(move |part| (node, part)));
        let found = parts.filter_map(|(node, part)| wanted(part).map(|(order, part)| (order, node, part)));
        let mut found: Vec<(i64, usize, &T)> = found.filter(|(_, node, _)| is_here(*node)).collect();
        if self == Self::Loaded {
            found.sort_by_key(|(order, node, _)| (*order, *node));
        } else {
            found.sort_by_cached_key(|(_, node, _)| leaves_first(nodes, ranks, *node));
        }
        found.into_iter().map(|(_, node, part)| (node, part)).collect()
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Change {
    Place,
    Turn,
    Size,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Side {
    #[default]
    Alone,
    Host,
    Guest,
    Server,
}

impl Side {
    pub fn is_online(self) -> bool {
        self != Self::Alone
    }

    pub fn makes_shared_things(self) -> bool {
        matches!(self, Self::Alone | Self::Server)
    }
}

#[derive(Clone)]
pub struct Stage {
    pub scene: Scene,
    pub random: UnityRandom,
    pub side: Side,
    pub left_out: Vec<String>,
    pub any_input: bool,
    pub has_played: bool,
    pub realtime_seconds: Option<f32>,
    constant_forces: Vec<(BodyId, ConstantForce)>,
    switched_on: u64,
}

#[derive(Clone, Debug, Default)]
pub struct Added {
    pub bodies: Vec<Option<BodyId>>,
    colliders: Vec<Attached>,
    joints: Vec<(usize, JointId)>,
    ranks: Vec<usize>,
}

#[derive(Clone, Copy, Debug)]
struct Attached {
    node: usize,
    solid: Option<(ShapeId, Vec3, Outline)>,
    is_trigger: bool,
}

impl Added {
    pub fn colliders_of(&self, node: usize) -> usize {
        self.colliders.iter().filter(|own| own.node == node).count()
    }

    pub fn has_shape(&self, shape: ShapeId) -> bool {
        self.node_of(shape).is_some()
    }

    pub fn shapes_at(&self, node: usize) -> impl Iterator<Item = ShapeId> {
        let own = self.colliders.iter().filter(move |own| own.node == node);
        own.filter_map(|own| own.solid.map(|(solid, ..)| solid))
    }

    pub fn bodies_with_an_own_collider(&self) -> impl Iterator<Item = BodyId> {
        self.colliders.iter().filter_map(|own| self.bodies[own.node])
    }

    fn shapes_by_node(&self) -> impl Iterator<Item = (ShapeId, usize)> {
        self.colliders.iter().filter_map(|own| Some((own.solid?.0, own.node)))
    }

    fn shapes(&self) -> impl DoubleEndedIterator<Item = ShapeId> {
        self.colliders.iter().filter_map(|own| own.solid.map(|(solid, ..)| solid))
    }

    pub fn is_on_the_object_of_a_body(&self, shape: ShapeId) -> bool {
        self.node_of(shape).is_some_and(|node| self.bodies[node].is_some())
    }

    pub fn node_of(&self, shape: ShapeId) -> Option<usize> {
        self.colliders.iter().find(|own| own.solid.is_some_and(|(solid, ..)| solid == shape)).map(|own| own.node)
    }

    fn split_off(&mut self, first: usize) -> Self {
        let colliders = self.colliders.extract_if(.., |own| own.node >= first);
        let joints = self.joints.extract_if(.., |(node, _)| *node >= first);
        Self {
            bodies: self.bodies.split_off(first),
            colliders: colliders.map(|own| Attached { node: own.node - first, ..own }).collect(),
            joints: joints.map(|(node, joint)| (node - first, joint)).collect(),
            ranks: self.ranks.split_off(first).into_iter().map(|rank| rank - first).collect(),
        }
    }
}

struct Builder<'a> {
    nodes: &'a [Node],
    place: Option<Transform>,
    making: Making,
    added: Added,
    before: &'a [Option<Body>],
    stage: &'a mut Stage,
}

fn untie(node: &mut Node) {
    while let Some(place) = node.parts.iter().position(|part| matches!(part, Part::Joint(_))) {
        node.parts.remove(place);
        if place < node.file_orders.len() {
            node.file_orders.remove(place);
        }
    }
}

impl Stage {
    pub fn new(settings: &PhysicsSettings) -> Self {
        let gravity = vec3(0.0, settings.gravity, 0.0);
        let mut scene = Scene::new(Settings { gravity, step_seconds: settings.step_seconds, ..Settings::default() });
        for (met, mask) in scene.layers_met.iter_mut().zip(&settings.layer_masks) {
            *met = *mask;
        }
        Self {
            scene,
            random: UnityRandom::new(0),
            side: Side::default(),
            left_out: vec![],
            any_input: false,
            has_played: false,
            realtime_seconds: None,
            constant_forces: vec![],
            switched_on: 0,
        }
    }

    /// The engine updates scripts in the order in which their objects were switched on.
    pub fn next_in_the_order_of_updates(&mut self) -> u64 {
        self.switched_on += 1;
        self.switched_on
    }

    pub fn add(&mut self, tree: &Tree, place: Option<Transform>) -> Vec<Option<BodyId>> {
        self.load(tree, place).bodies
    }

    pub fn load(&mut self, tree: &Tree, place: Option<Transform>) -> Added {
        self.make(tree, place, Making::Loaded, &[])
    }

    /// The engine makes what is in one scene file in the order of that file, whichever tree it belongs to.
    pub(crate) fn load_together(&mut self, [first, second]: [&Tree; 2]) -> [Added; 2] {
        let in_the_first = first.nodes.len();
        let mut both = first.clone();
        both.nodes.extend(
            second
                .nodes
                .iter()
                .cloned()
                .map(|node| Node { parent: node.parent.map(|parent| parent + in_the_first as NodeId), ..node }),
        );
        let mut first = self.load(&both, None);
        let second = first.split_off(in_the_first);
        [first, second]
    }

    pub fn switch_on(&mut self, tree: &Tree, place: Transform) -> Added {
        self.make(tree, Some(place), Making::SwitchedOn, &[])
    }

    pub fn switch_on_again(&mut self, tree: &Tree, place: Transform, before: &[Option<Body>]) -> Added {
        self.make(tree, Some(place), Making::SwitchedOn, before)
    }

    pub fn switch_off(&mut self, tree: &Tree, added: &Added) {
        for body in from_the_leaves(&tree.nodes, &added.ranks, 0).into_iter().filter_map(|node| added.bodies[node]) {
            self.remove(body);
        }
    }

    fn make(&mut self, tree: &Tree, place: Option<Transform>, making: Making, before: &[Option<Body>]) -> Added {
        let nodes = &tree.nodes;
        let nothing = Added { bodies: vec![None; nodes.len()], ranks: (0..nodes.len()).collect(), ..Added::default() };
        let mut builder = Builder { before, ..Builder::of(self, tree, place, making, nothing) };
        builder.raise(|_| true);
        builder.added
    }

    pub fn set_kinematic(
        &mut self,
        tree: &mut Tree,
        place: Option<Transform>,
        added: &mut Added,
        (node, on): (usize, bool),
    ) {
        let Some(body) = added.bodies[node] else { return };
        if self.scene.bodies[body].is_kinematic == on {
            return;
        }
        self.scene.set_kinematic(body, on);
        for part in &mut tree.nodes[node].parts {
            if let Part::Body(own) = part {
                own.kinematic = on;
            }
        }
        let mut builder = Builder::of(self, tree, place, Making::SwitchedOn, std::mem::take(added));
        builder.weigh_the_holder_of(node);
        *added = builder.added;
    }

    /// The engine weighs a body once more when its constraints change.
    pub fn set_constraints(&mut self, tree: &Tree, place: Transform, added: &Added, (node, constraints): (usize, u8)) {
        let Some(body) = added.bodies[node] else { return };
        self.scene.bodies[body].locks = Locks::from_flags(constraints);
        Builder::of(self, tree, Some(place), Making::Loaded, added.clone()).weigh_the_holder_of(node);
    }

    /// What an object loses is only destroyed at the end of a frame, so its body is weighed with the new things beside it.
    pub fn hang_in_place_of_everything_below(
        &mut self,
        (tree, root): (&mut Tree, Transform),
        added: &mut Added,
        hung: &Tree,
    ) {
        let first = tree.nodes.len();
        let below_the_root = |node: &Node| Node {
            parent: Some(node.parent.map_or(0, |parent| parent + first as NodeId)),
            ..node.clone()
        };
        tree.nodes.extend(hung.nodes.iter().map(below_the_root));
        added.bodies.resize(tree.nodes.len(), None);
        added.ranks.extend(first..tree.nodes.len());
        let mut builder = Builder::of(self, tree, Some(root), Making::Loaded, std::mem::take(added));
        builder.raise(|node| node >= first);
        *added = builder.added;
        for child in (1..first).filter(|node| tree.nodes[*node].parent == Some(0)).collect::<Vec<_>>() {
            self.set_active(tree, Some(root), added, (child, false));
        }
        for node in &mut tree.nodes[1..first] {
            node.parts.clear();
        }
    }

    pub fn set_layer(&mut self, tree: &mut Tree, added: &Added, (node, layer): (usize, u8)) {
        tree.nodes[node].layer = layer;
        if let Some(body) = added.bodies[node] {
            self.scene.bodies[body].layer = layer;
        }
        for shape in added.colliders.iter().filter(|own| own.node == node).filter_map(|own| own.solid) {
            self.scene.set_layer(shape.0, layer);
        }
    }

    fn remove_colliders_without_a_body(&mut self, tree: &Tree, added: &mut Added, node: usize) {
        if !added.colliders.iter().any(|collider| collider.node == node) {
            return;
        }
        let mut builder = Builder::of(self, tree, None, Making::SwitchedOn, std::mem::take(added));
        if builder.holder(node).is_none() {
            builder.remove_colliders(node);
        }
        *added = builder.added;
    }

    pub fn take_apart(&mut self, tree: &mut Tree, place: Option<Transform>, added: &mut Added, top: usize) {
        let ties: Vec<_> = added.joints.extract_if(.., |(node, _)| is_under(&tree.nodes, *node, top)).collect();
        for (node, joint) in ties {
            self.scene.remove_joint(joint);
            untie(&mut tree.nodes[node]);
        }
        self.switch_colliders(tree, place, added, (top, false));
    }

    pub fn set_active(
        &mut self,
        tree: &mut Tree,
        place: Option<Transform>,
        added: &mut Added,
        (node, on): (usize, bool),
    ) {
        tree.nodes[node].active = on;
        if !on {
            self.remember_who_is_smoothed(tree, added, node);
        }
        let mut builder = Builder::of(self, tree, place, Making::SwitchedOn, std::mem::take(added));
        if on {
            builder.raise(|below| is_under(&tree.nodes, below, node));
        } else {
            builder.clear(node);
        }
        *added = builder.added;
    }

    fn remember_who_is_smoothed(&self, tree: &mut Tree, added: &Added, top: usize) {
        for node in from_the_leaves(&tree.nodes, &added.ranks, top) {
            let Some(body) = added.bodies[node] else { continue };
            for part in &mut tree.nodes[node].parts {
                if let Part::Body(own) = part {
                    own.is_smoothed = self.scene.smooths(body);
                }
            }
        }
    }

    /// Scripts write the position first and then the rotation, and a write that changes nothing never reaches the engine.
    /// It takes what a write leaves out from the body, and weighs the body again for each collider below it. A turn moves
    /// what hangs below, so there it writes both.
    pub fn put(
        &mut self,
        tree: &mut Tree,
        root: impl Into<Option<Transform>>,
        added: &Added,
        (node, there): (usize, Local),
    ) {
        let (root, before) = (root.into(), local(&tree.nodes[node]));
        tree.nodes[node].position = there.position.to_array();
        if before.position != there.position {
            self.write(tree, root, added, (node, Change::Place), |now, _, object| Transform {
                position: object.position,
                ..now
            });
        }
        let Quat { x, y, z, w } = there.rotation;
        tree.nodes[node].rotation = [x, y, z, w];
        if before.rotation != there.rotation {
            self.write(tree, root, added, (node, Change::Turn), |now, below, object| {
                if below { object } else { Transform { rotation: object.rotation, ..now } }
            });
        }
    }

    pub fn stretch(&mut self, tree: &mut Tree, root: Option<Transform>, added: &Added, (top, scale): (usize, Vec3)) {
        if vector(tree.nodes[top].scale) == scale {
            return;
        }
        tree.nodes[top].scale = scale.to_array();
        self.write(tree, root, added, (top, Change::Size), |_, _, object| object);
    }

    /// An object that gets another parent stays where it is but for its last bits, and the engine tells its body of those.
    pub(crate) fn follow_a_new_parent(&mut self, tree: &Tree, added: &Added, node: usize) {
        self.write(tree, None, added, (node, Change::Place), |_, _, object| object);
    }

    /// The engine makes a target for a held body of what a write changed, and a turn also moves what hangs below.
    fn write(
        &mut self,
        tree: &Tree,
        root: Option<Transform>,
        added: &Added,
        (top, change): (usize, Change),
        written: impl Fn(Transform, bool, Transform) -> Transform,
    ) {
        for (node, body) in added.bodies.iter().enumerate().filter_map(|(node, body)| Some((node, (*body)?))) {
            if is_under(&tree.nodes, node, top) {
                if change == Change::Size && is_weighed_before_it_is_placed(&tree.nodes[node]) {
                    let is_its_own = |collider: &Attached| collider.node == node;
                    Builder::of(self, tree, root, Making::SwitchedOn, added.clone())
                        .change_colliders(is_its_own, change);
                }
                let own = object(&tree.nodes, root, node);
                let place = written(self.scene.bodies[body].pose(), node != top, own.place());
                self.scene.place(body, &Transform { rotation: unity::pose_rotation(place.rotation), ..place });
                if self.scene.bodies[body].is_kinematic {
                    match change {
                        Change::Place => self.scene.lead(body, place.position),
                        Change::Turn if node == top => self.scene.lead_the_turn(body, place.rotation),
                        _ => self.scene.lead_to(body, &Transform { rotation: place.rotation.normalized(), ..place }),
                    }
                    if change == Change::Size {
                        self.scene.count_its_old_pairs_again(body);
                    }
                }
                self.scene.stored_places.insert(body, own.own());
                if let Some(parent) = tree.nodes[node].parent {
                    self.scene.parents.insert(body, object(&tree.nodes, root, parent as usize));
                }
            }
        }
        let is_left = |collider: &Attached| {
            let node = &tree.nodes[collider.node];
            is_under(&tree.nodes, collider.node, top)
                && !(change == Change::Size && is_weighed_before_it_is_placed(node))
        };
        Builder::of(self, tree, root, Making::SwitchedOn, added.clone()).change_colliders(is_left, change);
    }

    pub fn move_colliders(&mut self, tree: &Tree, root: Transform, added: &Added, under: usize) {
        Builder::of(self, tree, Some(root), Making::SwitchedOn, added.clone()).move_colliders(under, Change::Place);
    }

    pub fn resize_colliders(&mut self, tree: &Tree, root: Transform, added: &Added, under: usize) {
        Builder::of(self, tree, Some(root), Making::SwitchedOn, added.clone()).move_colliders(under, Change::Size);
    }

    pub fn switch_colliders(
        &mut self,
        tree: &mut Tree,
        place: Option<Transform>,
        added: &mut Added,
        (under, on): (usize, bool),
    ) {
        let mut switched = vec![];
        for node in (0..tree.nodes.len()).filter(|node| is_under(&tree.nodes, *node, under)).collect::<Vec<_>>() {
            for part in &mut tree.nodes[node].parts {
                if let Part::Collider(collider) = part
                    && collider.enabled != on
                {
                    collider.enabled = on;
                    switched.push((node, collider.clone()));
                }
            }
        }

        let mut builder = Builder::of(self, tree, place, Making::SwitchedOn, std::mem::take(added));
        for (node, collider) in &switched {
            if on {
                builder.add_collider(*node, collider);
            } else {
                builder.remove_colliders(*node);
            }
        }
        *added = builder.added;
    }

    pub fn set_constant_force(&mut self, body: BodyId, force: Vec3) {
        for (_, own) in self.constant_forces.iter_mut().filter(|(pushed, _)| *pushed == body) {
            own.force = force.to_array();
        }
    }

    /// Unity weighs a body twice when one of its triggers comes on. When any collider goes, it doesn't weigh the body.
    pub fn switch_triggers(&mut self, tree: &Tree, root: Transform, added: &mut Added, top: usize, are_on: bool) {
        const TIMES_WEIGHED: usize = 2;
        let goes = |own: &mut Attached| own.is_trigger && is_under(&tree.nodes, own.node, top);
        for (shape, ..) in added.colliders.extract_if(.., goes).filter_map(|own| own.solid) {
            self.scene.remove_shape(shape);
        }
        if !are_on {
            return;
        }
        let mut builder = Builder::of(self, tree, Some(root), Making::SwitchedOn, std::mem::take(added));
        for node in (0..tree.nodes.len()).filter(|node| is_under(&tree.nodes, *node, top)) {
            let triggers = tree.nodes[node].parts.iter().filter_map(|part| match part {
                Part::Collider(own) if own.enabled && own.trigger => Some(own),
                _ => None,
            });
            for trigger in triggers {
                let solid = builder.shape_of(node, trigger);
                builder.added.colliders.push(Attached { node, solid, is_trigger: true });
                (0..TIMES_WEIGHED).for_each(|_| builder.weigh_the_holder_of(node));
            }
        }
        *added = builder.added;
    }

    /// Where a collider sits in its body is worked out through the world, with the rounding of the place it has then.
    pub fn place_colliders(&mut self, body: BodyId, node: &Node, object: &Object) {
        let outlines = node.parts.iter().filter_map(|part| match part {
            Part::Collider(collider) if collider.enabled && !collider.trigger => outline(&collider.shape),
            _ => None,
        });
        let shapes = self.scene.shapes_of(body).iter().copied().filter(|shape| !self.scene.shapes[*shape].is_trigger);
        let shapes: Vec<ShapeId> = shapes.collect();
        for (shape, (center, outline)) in shapes.into_iter().zip(outlines) {
            self.scene.shapes[shape].place = unity::place_in_body(object, object, vector(center), outline);
        }
    }

    pub fn add_constant_force(&mut self, body: BodyId, force: ConstantForce) {
        self.constant_forces.push((body, force));
    }

    pub fn stop_constant_forces(&mut self, body: BodyId) {
        self.constant_forces.retain(|(pushed, _)| *pushed != body);
    }

    pub fn remove(&mut self, body: BodyId) {
        self.constant_forces.retain(|(pushed, _)| *pushed != body);
        self.scene.remove(body);
    }

    pub fn tie(
        &mut self,
        (body, place): (BodyId, &Object),
        other: Option<(BodyId, &Object)>,
        joint: &Joint,
    ) -> JointId {
        let anchors = unity::Anchors {
            own: vector(joint.anchor),
            connected: (!joint.finds_connected_anchor).then(|| vector(joint.connected_anchor)),
            axis: vector(joint.axis),
            secondary: vector(joint.secondary_axis),
        };
        let frames_in_body = unity::joint_frames(place, other.map(|(_, there)| there), &anchors);
        let bodies = [Some(body), other.map(|(body, _)| body)];
        let [y, z] = joint.swing_limits;
        let tied = self.scene.add_joint(Link {
            bodies,
            bodies_collide: joint.collide_connected,
            frames_in_body,
            linear: joint.linear.map(freedom),
            twist: freedom(joint.angular[0]),
            swing: [
                unity::allowed_swing(freedom(joint.angular[1]), y),
                unity::allowed_swing(freedom(joint.angular[2]), z),
            ],
            linear_limit: joint.linear_limit,
            twist_limits: joint.twist_limits.map(unity::radians),
            swing_limits: joint.swing_limits.map(unity::radians),
            linear_give: give(joint.linear_give),
            twist_give: give(joint.twist_give),
            swing_give: give(joint.swing_give),
            twist_drive: drive(&joint.twist_drive),
            swing_drive: drive(&joint.swing_drive),
            target: Quat::IDENTITY,
            projection_distance: joint.projection_distance,
            break_force: joint.break_force,
        });
        for (body, object) in std::iter::once((body, place)).chain(other) {
            self.fetch_pose_from_transform(body, object);
        }
        tied
    }

    pub(crate) fn fetch_pose_from_transform(&mut self, body: BodyId, object: &Object) {
        self.scene.place(body, &object.pose());
        self.scene.stored_places.insert(body, object.own());
        if self.scene.bodies[body].is_kinematic {
            self.scene.wake_with_its_object(body);
            self.scene.lead_to(body, &object.still_pose());
        }
    }

    pub fn step(&mut self) {
        self.push();
        self.scene.step();
    }

    /// The game adds constant forces before its scripts run, and the engine steps after them.
    pub fn push(&mut self) {
        let is_on = |part: &Vec3| *part != Vec3::ZERO;
        for (body, own) in &self.constant_forces {
            let body = &mut self.scene.bodies[*body];
            let rotation = body.pose().rotation;
            let turned = |part: [f32; 3]| rotation.rotate(vector(part));
            for force in [vector(own.force), turned(own.relative_force)].into_iter().filter(is_on) {
                body.shove(force, Push::Force);
            }
            for torque in [vector(own.torque), turned(own.relative_torque)].into_iter().filter(is_on) {
                body.twist(torque, Push::Force);
            }
        }
    }
}

impl<'a> Builder<'a> {
    fn of(stage: &'a mut Stage, tree: &'a Tree, place: Option<Transform>, making: Making, added: Added) -> Self {
        Self { nodes: &tree.nodes, place, making, added, before: &[], stage }
    }

    fn raise(&mut self, is_here: impl Fn(usize) -> bool) {
        let nodes = self.nodes;
        for (node, body) in self.making.in_order(nodes, &self.added.ranks, &is_here, |part| match part {
            Part::Body(body) => Some((body.file_order, body)),
            _ => None,
        }) {
            self.add_body(node, body);
        }
        for (node, own) in nodes.iter().enumerate() {
            let above = own.parent.and_then(|parent| self.added.bodies[parent as usize]);
            if let Some((body, above)) = self.added.bodies[node].zip(above) {
                self.stage.scene.hangs_from.insert(body, above);
            }
        }
        let mut colliders = self.making.in_order(nodes, &self.added.ranks, &is_here, |part| match part {
            Part::Collider(collider) => Some((collider.file_order, collider)),
            _ => None,
        });
        if self.making != Making::Loaded {
            colliders.sort_by_cached_key(|(node, _)| {
                let holder = self.holder(*node);
                (holder.map_or((true, vec![]), |holder| (false, leaves_first(nodes, &self.added.ranks, holder))), *node)
            });
        }
        for (node, collider) in colliders {
            self.add_collider(node, collider);
        }
        for _ in 0..self.making.rounds_of_weighing_at_the_end() {
            for Attached { node, .. } in self.added.colliders.clone() {
                if is_here(node) {
                    self.weigh_the_holder_of(node);
                }
            }
        }
        for (node, joint) in self.making.in_order(nodes, &self.added.ranks, &is_here, |part| match part {
            Part::Joint(joint) => Some((joint.file_order, joint)),
            _ => None,
        }) {
            self.add_joint(node, joint);
        }
        self.add_constant_forces(is_here);
    }

    fn clear(&mut self, top: usize) {
        for node in from_the_leaves(self.nodes, &self.added.ranks, top) {
            for (_, joint) in self.added.joints.extract_if(.., |(own, _)| *own == node) {
                self.stage.scene.remove_joint(joint);
            }
            self.remove_colliders(node);
            if let Some(body) = self.added.bodies[node].take() {
                self.stage.remove(body);
            }
        }
    }

    fn object(&self, node: usize) -> Object {
        object(self.nodes, self.place, node)
    }

    fn holder(&self, node: usize) -> Option<usize> {
        let has_body = self.nodes[node].parts.iter().any(|part| matches!(part, Part::Body(_)));
        if has_body { Some(node) } else { self.nodes[node].parent.and_then(|parent| self.holder(parent as usize)) }
    }

    fn add_body(&mut self, node: usize, body: &sf_maps::Body) {
        if !is_active(self.nodes, node) {
            return;
        }
        let top_spin = self.nodes[node].parts.iter().find_map(|part| match part {
            Part::MaxAngularVelocity { radians_per_second } => Some(*radians_per_second),
            _ => None,
        });
        let mut made = Body {
            center_to_world: Transform::IDENTITY,
            center_in_body: Transform::IDENTITY,
            center_before: None,
            velocity: Vec3::ZERO,
            spin: Vec3::ZERO,
            mass: body.mass,
            inverse_mass: 1.0 / body.mass,
            inverse_inertia: vec3(1.0, 1.0, 1.0),
            drag: body.drag,
            spin_drag: body.angular_drag,
            top_spin: top_spin.unwrap_or(UNITY_TOP_SPIN),
            locks: Locks::from_flags(body.constraints),
            gravity: body.gravity,
            is_kinematic: body.kinematic,
            layer: self.nodes[node].layer,
            push: Vec3::ZERO,
            spin_push: Vec3::ZERO,
            kick: Vec3::ZERO,
            spin_kick: Vec3::ZERO,
            sleep: Sleep::default(),
        };
        let object = self.object(node);
        made.set_pose(&object.pose());
        if let Some(before) = self.before.get(node).copied().flatten() {
            let Body { center_to_world, center_in_body, center_before, inverse_inertia, sleep, .. } = made;
            let Body { layer, push, spin_push, kick, spin_kick, .. } = made;
            let of_the_engine =
                Body { center_to_world, center_in_body, center_before, inverse_inertia, sleep, ..before };
            made = Body { layer, push, spin_push, kick, spin_kick, ..of_the_engine };
            made.forget_its_speed_on_locked_axes();
        }
        let sf_maps::Body { is_smoothed, collides_continuously, .. } = *body;
        let body = self.stage.scene.add(made);
        if is_smoothed {
            self.stage.scene.smooth(body);
        }
        if collides_continuously {
            self.stage.scene.collide_continuously(body);
        }
        self.stage.scene.stored_places.insert(body, object.own());
        if let Some(parent) = self.nodes[node].parent {
            self.stage.scene.parents.insert(body, self.object(parent as usize));
        }
        self.added.bodies[node] = Some(body);
    }

    fn add_collider(&mut self, node: usize, collider: &Collider) {
        if !is_active(self.nodes, node) || !collider.enabled {
            return;
        }
        let solid = self.shape_of(node, collider);
        if solid.is_none() && !collider.trigger {
            self.stage.left_out.push(format!("{}: a mesh collider without a hull", self.nodes[node].name));
            return;
        }
        self.attach(Attached { node, solid, is_trigger: collider.trigger });
    }

    fn shape_of(&mut self, node: usize, collider: &Collider) -> Option<(ShapeId, Vec3, Outline)> {
        let (center, outline) = outline(&collider.shape)?;
        let holder = self.holder(node);
        let body = holder.and_then(|holder| self.added.bodies[holder]);
        let (object, place) = (self.object(node), self.collider_place(node, vector(center), outline));
        let form = match &collider.shape {
            Shape::Mesh { vertices, .. } => {
                let points: Vec<Vec3> = vertices.iter().copied().map(vector).collect();
                let convex = Convex::of(&points)?;
                Form::Hull(Arc::new(sf_physics::Solid::new(convex, object.scale())))
            }
            _ => unity::form(&object, outline),
        };
        let hearers = holder.into_iter().chain([node]);
        let shape = self.stage.scene.add_shape(Solid {
            body,
            layer: self.nodes[node].layer,
            place,
            form,
            surface: surface(&collider.surface),
            is_trigger: collider.trigger,
            hears_lasting_touches: hearers.flat_map(|node| &self.nodes[node].parts).any(hears_lasting_touches),
        });
        Some((shape, vector(center), outline))
    }

    fn attach(&mut self, collider: Attached) {
        self.added.colliders.push(collider);
        for _ in 0..self.making.times_weighed_for_a_collider() {
            self.weigh_the_holder_of(collider.node);
        }
    }

    fn remove_colliders(&mut self, node: usize) {
        if !self.added.colliders.iter().any(|collider| collider.node == node) {
            return;
        }
        let (gone, left): (Vec<_>, Vec<_>) =
            std::mem::take(&mut self.added.colliders).into_iter().partition(|collider| collider.node == node);
        self.added.colliders = left;
        for (shape, ..) in gone.into_iter().filter_map(|collider| collider.solid) {
            self.stage.scene.remove_shape(shape);
        }
    }

    fn collider_place(&self, node: usize, center: Vec3, outline: Outline) -> Transform {
        let object = self.object(node);
        match self.holder(node).filter(|holder| self.added.bodies[*holder].is_some()) {
            Some(holder) => unity::place_in_body(&self.object(holder), &object, center, outline),
            None => unity::place_in_world(&object, center, outline),
        }
    }

    /// The engine is done with one collider before it turns to the next: the body weighs one that has grown beside others
    /// that have not.
    fn move_colliders(&mut self, under: usize, change: Change) {
        let nodes = self.nodes;
        self.change_colliders(|collider| is_under(nodes, collider.node, under), change);
    }

    fn change_colliders(&mut self, is_changed: impl Fn(&Attached) -> bool, change: Change) {
        let mut moved: Vec<Attached> = self.added.colliders.iter().copied().filter(is_changed).collect();
        moved.sort_by_key(|collider| collider.node);
        for Attached { node, solid, .. } in moved {
            if let Some((shape, center, outline)) = solid {
                if change == Change::Size {
                    self.resize(node, shape, outline);
                }
                let there = self.collider_place(node, center, outline);
                self.stage.scene.move_shape(shape, there);
            }
            if change == Change::Size || self.holder(node) != Some(node) {
                self.weigh_the_holder_of(node);
                if let Some(body) = self.holder(node).and_then(|holder| self.added.bodies[holder]) {
                    self.stage.scene.bodies[body].sleep.disturb();
                }
            }
        }
    }

    fn resize(&mut self, node: usize, shape: ShapeId, outline: Outline) {
        let object = self.object(node);
        let form = match &self.stage.scene.shapes[shape].form {
            Form::Hull(solid) => Form::Hull(Arc::new(sf_physics::Solid::new(solid.convex.clone(), object.scale()))),
            _ => unity::form(&object, outline),
        };
        self.stage.scene.resize_shape(shape, form);
    }

    fn weigh_the_holder_of(&mut self, node: usize) {
        let Some((node, body)) = self.holder(node).and_then(|holder| Some((holder, self.added.bodies[holder]?))) else {
            return;
        };
        let mass = self.nodes[node].parts.iter().find_map(|part| match part {
            Part::Body(body) => Some(body.mass),
            _ => None,
        });
        let attached = self.added.colliders.iter().filter_map(|own| own.solid);
        let own = attached.map(|(shape, ..)| &self.stage.scene.shapes[shape]);
        let own = own.filter(|own| own.body == Some(body) && !own.is_trigger);
        let balance = Balance::of(mass.unwrap_or(1.0), own.map(|shape| (&shape.form, shape.place)));
        let object = self.object(node);
        self.stage.scene.weigh(body, &balance, &object.place());
        self.stage.scene.stored_places.insert(body, object.own());
    }

    fn add_joint(&mut self, node: usize, joint: &Joint) {
        let Some(body) = self.added.bodies[node] else { return };
        let other =
            joint.connected.map(|other| other as usize).and_then(|holder| Some((self.added.bodies[holder]?, holder)));
        let there = other.map(|(body, holder)| (body, self.object(holder)));
        let tied =
            self.stage.tie((body, &self.object(node)), there.as_ref().map(|(body, there)| (*body, there)), joint);
        self.added.joints.push((node, tied));
    }

    fn add_constant_forces(&mut self, is_here: impl Fn(usize) -> bool) {
        for (node, own) in self.nodes.iter().enumerate().filter(|(node, _)| is_here(*node)) {
            let Some(body) = &self.added.bodies[node] else { continue };
            let forces = own.parts.iter().filter_map(|part| match part {
                Part::ConstantForce(force) => Some((*body, *force)),
                _ => None,
            });
            self.stage.constant_forces.extend(forces);
        }
    }
}

fn hears_lasting_touches(part: &Part) -> bool {
    matches!(part, Part::Flesh { .. } | Part::Treadmill | Part::Pillar { .. })
}

/// Unity tells the parts of an object of a change in their order. Where a collider stands before the body, the body is
/// weighed first and only then placed, which takes the rounding of the weighing away again.
fn is_weighed_before_it_is_placed(node: &Node) -> bool {
    let first = |is_one: fn(&Part) -> bool| node.parts.iter().position(is_one);
    let [collider, body] =
        [first(|part| matches!(part, Part::Collider(_))), first(|part| matches!(part, Part::Body(_)))];
    collider.zip(body).is_some_and(|(collider, body)| collider < body)
}

pub fn local(own: &Node) -> Local {
    let [x, y, z, w] = own.rotation;
    Local { position: vector(own.position), rotation: Quat { x, y, z, w }, scale: vector(own.scale) }
}

fn object(nodes: &[Node], root: Option<Transform>, node: usize) -> Object {
    let place = |node: usize| match root.filter(|_| nodes[node].parent.is_none()) {
        Some(Transform { position, rotation }) => Local { position, rotation, ..local(&nodes[node]) },
        None => local(&nodes[node]),
    };
    let above = std::iter::successors(nodes[node].parent, |parent| nodes[*parent as usize].parent);
    Object::new(place(node), above.map(|parent| place(parent as usize)))
}

fn outline(shape: &Shape) -> Option<([f32; 3], Outline)> {
    Some(match shape {
        Shape::Box { center, size } => (*center, Outline::Box { size: vector(*size) }),
        Shape::Sphere { center, radius } => (*center, Outline::Sphere { radius: *radius }),
        Shape::Capsule { center, radius, height, axis } => {
            (*center, Outline::Capsule { radius: *radius, height: *height, direction: usize::from(*axis) })
        }
        Shape::Mesh { convex: true, .. } => ([0.0; 3], Outline::Box { size: Vec3::ZERO }),
        Shape::Mesh { convex: false, .. } => return None,
    })
}

fn vector([x, y, z]: [f32; 3]) -> Vec3 {
    vec3(x, y, z)
}

fn freedom(motion: Motion) -> Freedom {
    match motion {
        Motion::Locked => Freedom::Locked,
        Motion::Limited => Freedom::Limited,
        Motion::Free => Freedom::Free,
    }
}

fn give(give: sf_maps::Give) -> Give {
    Give { spring: give.spring, damper: give.damper }
}

fn drive(drive: &sf_maps::Drive) -> Drive {
    Drive { spring: drive.spring, damper: drive.damper, most_force: drive.max_force }
}

fn surface(surface: &sf_maps::Surface) -> Surface {
    let combine = |rule: Combine| match rule {
        Combine::Average => sf_physics::Combine::Average,
        Combine::Multiply => sf_physics::Combine::Multiply,
        Combine::Minimum => sf_physics::Combine::Minimum,
        Combine::Maximum => sf_physics::Combine::Maximum,
    };
    Surface {
        dynamic_friction: surface.dynamic_friction,
        static_friction: surface.static_friction,
        bounce: surface.bounciness,
        friction_combine: combine(surface.friction_combine),
        bounce_combine: combine(surface.bounce_combine),
    }
}

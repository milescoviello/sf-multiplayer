use std::sync::Arc;

mod level;
mod scripts;

pub use level::Level;

use sf_maps::{Collider, Combine, ConstantForce, Joint, Motion, Node, Part, PhysicsSettings, Shape, Tree};
use sf_physics::cook::Convex;
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::unity::{self, Local, Object, Outline};
use sf_physics::{
    Balance, Body, BodyId, Drive, Form, Freedom, Give, Joint as Link, JointId, Locks, Push, Scene, Settings,
    Shape as Solid, ShapeId, Sleep, Surface, UNITY_TOP_SPIN,
};

/// The engine numbers bodies and shapes as they are made. Unity makes what it loads in the order of its file, and what
/// it only switches on in the order of the tree. Each time it weighs a body it rounds its place, so how often it does
/// that shows as well: the numbers are measured in the game.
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
        wanted: impl Fn(&'a Part) -> Option<(i64, &'a T)>,
    ) -> Vec<(usize, &'a T)> {
        let parts = nodes.iter().enumerate().flat_map(|(node, own)| own.parts.iter().map(move |part| (node, part)));
        let mut found: Vec<(i64, usize, &T)> =
            parts.filter_map(|(node, part)| wanted(part).map(|(order, part)| (order, node, part))).collect();
        if self == Self::Loaded {
            found.sort_by_key(|(order, node, _)| (*order, *node));
        }
        found.into_iter().map(|(_, node, part)| (node, part)).collect()
    }
}

#[derive(Clone)]
pub struct Stage {
    pub scene: Scene,
    pub left_out: Vec<String>,
    constant_forces: Vec<(BodyId, ConstantForce)>,
}

#[derive(Clone, Debug, Default)]
pub struct Added {
    pub bodies: Vec<Option<BodyId>>,
    colliders: Vec<Attached>,
}

#[derive(Clone, Copy, Debug)]
struct Attached {
    node: usize,
    solid: Option<(ShapeId, Vec3, Outline)>,
}

struct Builder<'a> {
    nodes: &'a [Node],
    place: Option<Transform>,
    making: Making,
    added: Added,
    stage: &'a mut Stage,
}

impl Stage {
    pub fn new(settings: &PhysicsSettings) -> Self {
        let gravity = vec3(0.0, settings.gravity, 0.0);
        let mut scene = Scene::new(Settings { gravity, step_seconds: settings.step_seconds, ..Settings::default() });
        for (met, mask) in scene.layers_met.iter_mut().zip(&settings.layer_masks) {
            *met = *mask;
        }
        Self { scene, left_out: vec![], constant_forces: vec![] }
    }

    pub fn add(&mut self, tree: &Tree, place: Option<Transform>) -> Vec<Option<BodyId>> {
        self.load(tree, place).bodies
    }

    pub fn load(&mut self, tree: &Tree, place: Option<Transform>) -> Added {
        self.make(tree, place, Making::Loaded)
    }

    /// What the game makes in one place and moves to another at once keeps the rounding of both.
    pub fn add_and_move(&mut self, tree: &Tree, born: Transform, to: Vec3) -> Vec<Option<BodyId>> {
        let added = self.make(tree, Some(born), Making::Loaded);
        if born.position != to {
            let root = Transform { position: to, ..born };
            self.write(tree, root, &added, 0, |now, _, object| Transform { position: object.position, ..now });
        }
        added.bodies
    }

    pub fn switch_on(&mut self, tree: &Tree, place: Transform) -> Added {
        self.make(tree, Some(place), Making::SwitchedOn)
    }

    fn make(&mut self, tree: &Tree, place: Option<Transform>, making: Making) -> Added {
        let nodes = &tree.nodes;
        let nothing = Added { bodies: vec![None; nodes.len()], colliders: vec![] };
        let mut builder = Builder::of(self, tree, place, making, nothing);
        for (node, body) in making.in_order(nodes, |part| match part {
            Part::Body(body) => Some((body.file_order, body)),
            _ => None,
        }) {
            builder.add_body(node, body);
        }
        for (node, collider) in making.in_order(nodes, |part| match part {
            Part::Collider(collider) => Some((collider.file_order, collider)),
            _ => None,
        }) {
            builder.add_collider(node, collider);
        }
        for _ in 0..making.rounds_of_weighing_at_the_end() {
            for Attached { node, .. } in builder.added.colliders.clone() {
                builder.weigh_the_holder_of(node);
            }
        }
        for (node, joint) in making.in_order(nodes, |part| match part {
            Part::Joint(joint) => Some((joint.file_order, joint)),
            _ => None,
        }) {
            builder.add_joint(node, joint);
        }
        builder.add_constant_forces();
        builder.added
    }

    /// Scripts write the position first and then the rotation, and a write that changes nothing never reaches the engine.
    /// It takes what a write leaves out from the body, and weighs the body again for each collider below it. A turn moves
    /// what hangs below, so there it writes both.
    pub fn put(&mut self, tree: &mut Tree, root: Transform, added: &Added, (node, there): (usize, Local)) {
        let before = local(&tree.nodes[node]);
        if before.position != there.position {
            tree.nodes[node].position = there.position.to_array();
            self.write(tree, root, added, node, |now, _, object| Transform { position: object.position, ..now });
        }
        if before.rotation != there.rotation {
            let Quat { x, y, z, w } = there.rotation;
            tree.nodes[node].rotation = [x, y, z, w];
            self.write(tree, root, added, node, |now, below, object| {
                if below { object } else { Transform { rotation: object.rotation, ..now } }
            });
        }
    }

    fn write(
        &mut self,
        tree: &Tree,
        root: Transform,
        added: &Added,
        top: usize,
        written: impl Fn(Transform, bool, Transform) -> Transform,
    ) {
        for (node, body) in added.bodies.iter().enumerate().filter_map(|(node, body)| Some((node, (*body)?))) {
            if is_under(&tree.nodes, node, top) {
                let own = object(&tree.nodes, Some(root), node);
                let place = written(self.scene.bodies[body].pose(), node != top, own.place());
                self.scene.place(body, &Transform { rotation: unity::pose_rotation(place.rotation), ..place });
                self.scene.stored_places.insert(body, own.own());
                if let Some(parent) = tree.nodes[node].parent {
                    self.scene.parents.insert(body, object(&tree.nodes, Some(root), parent as usize));
                }
            }
        }
        self.move_colliders(tree, root, added, top);
    }

    pub fn move_colliders(&mut self, tree: &Tree, place: Transform, added: &Added, under: usize) {
        Builder::of(self, tree, Some(place), Making::SwitchedOn, added.clone()).move_colliders(under);
    }

    pub fn enable_colliders(&mut self, tree: &mut Tree, place: Option<Transform>, added: &mut Added, under: usize) {
        let mut switched = vec![];
        for node in descendants(&tree.nodes, under) {
            for part in &mut tree.nodes[node].parts {
                if let Part::Collider(collider) = part
                    && !collider.enabled
                {
                    collider.enabled = true;
                    switched.push((node, collider.clone()));
                }
            }
        }
        let mut builder = Builder::of(self, tree, place, Making::Loaded, std::mem::take(added));
        for (node, collider) in &switched {
            builder.add_collider(*node, collider);
        }
        *added = builder.added;
    }

    pub fn set_constant_force(&mut self, body: BodyId, force: Vec3) {
        for (_, own) in self.constant_forces.iter_mut().filter(|(pushed, _)| *pushed == body) {
            own.force = force.to_array();
        }
    }

    /// Unity weighs a body twice when one of its triggers comes on, and not at all when it goes.
    pub fn switch_triggers(&mut self, tree: &Tree, root: Transform, added: &mut Added, top: usize, are_on: bool) {
        const TIMES_WEIGHED: usize = 2;
        let is_off = |own: &Attached| own.solid.is_none() && is_under(&tree.nodes, own.node, top);
        added.colliders.retain(|own| !is_off(own));
        if !are_on {
            return;
        }
        let mut builder = Builder::of(self, tree, Some(root), Making::SwitchedOn, std::mem::take(added));
        let is_trigger = |part: &Part| matches!(part, Part::Collider(own) if own.enabled && own.trigger);
        for node in (0..tree.nodes.len()).filter(|node| is_under(&tree.nodes, *node, top)) {
            for _ in tree.nodes[node].parts.iter().filter(|part| is_trigger(part)) {
                builder.added.colliders.push(Attached { node, solid: None });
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
        let shapes = self.scene.shapes.iter_mut().filter(|shape| shape.body == Some(body));
        for (shape, (center, outline)) in shapes.zip(outlines) {
            shape.place = unity::place_in_body(object, object, vector(center), outline);
        }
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
        });
        for (body, object) in std::iter::once((body, place)).chain(other) {
            self.scene.place(body, &object.pose());
            self.scene.stored_places.insert(body, object.own());
        }
        tied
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
        Self { nodes: &tree.nodes, place, making, added, stage }
    }

    fn is_active(&self, node: usize) -> bool {
        let own = &self.nodes[node];
        own.active && own.parent.is_none_or(|parent| self.is_active(parent as usize))
    }

    fn object(&self, node: usize) -> Object {
        object(self.nodes, self.place, node)
    }

    fn holder(&self, node: usize) -> Option<usize> {
        let has_body = self.nodes[node].parts.iter().any(|part| matches!(part, Part::Body(_)));
        if has_body { Some(node) } else { self.nodes[node].parent.and_then(|parent| self.holder(parent as usize)) }
    }

    fn add_body(&mut self, node: usize, body: &sf_maps::Body) {
        if !self.is_active(node) {
            return;
        }
        let top_spin = self.nodes[node].parts.iter().find_map(|part| match part {
            Part::MaxAngularVelocity { radians_per_second } => Some(*radians_per_second),
            _ => None,
        });
        let mut made = Body {
            center_to_world: Transform::IDENTITY,
            center_in_body: Transform::IDENTITY,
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
            push: Vec3::ZERO,
            spin_push: Vec3::ZERO,
            kick: Vec3::ZERO,
            spin_kick: Vec3::ZERO,
            sleep: Sleep::default(),
        };
        let object = self.object(node);
        made.set_pose(&object.pose());
        let body = self.stage.scene.add(made);
        self.stage.scene.stored_places.insert(body, object.own());
        if let Some(parent) = self.nodes[node].parent {
            self.stage.scene.parents.insert(body, self.object(parent as usize));
        }
        self.added.bodies[node] = Some(body);
    }

    fn add_collider(&mut self, node: usize, collider: &Collider) {
        if !self.is_active(node) || !collider.enabled {
            return;
        }
        // A trigger holds nothing up, but the engine weighs its body for it as for any other collider.
        if collider.trigger {
            self.attach(Attached { node, solid: None });
            return;
        }
        let Some((center, outline)) = outline(&collider.shape) else {
            self.stage.left_out.push(format!("{}: a mesh collider", self.nodes[node].name));
            return;
        };
        let holder = self.holder(node);
        let body = holder.and_then(|holder| self.added.bodies[holder]);
        let (object, place) = (self.object(node), self.collider_place(node, vector(center), outline));
        let form = match &collider.shape {
            Shape::Mesh { vertices, .. } => {
                let points: Vec<Vec3> = vertices.iter().copied().map(vector).collect();
                let Some(convex) = Convex::of(&points) else {
                    self.stage.left_out.push(format!("{}: a mesh without a hull", self.nodes[node].name));
                    return;
                };
                Form::Hull(Arc::new(sf_physics::Solid::new(convex, object.scale())))
            }
            _ => unity::form(&object, outline),
        };
        let shape = self.stage.scene.add_shape(Solid {
            body,
            layer: self.nodes[node].layer,
            place,
            form,
            surface: surface(&collider.surface),
        });
        self.attach(Attached { node, solid: Some((shape, vector(center), outline)) });
    }

    fn attach(&mut self, collider: Attached) {
        self.added.colliders.push(collider);
        for _ in 0..self.making.times_weighed_for_a_collider() {
            self.weigh_the_holder_of(collider.node);
        }
    }

    fn collider_place(&self, node: usize, center: Vec3, outline: Outline) -> Transform {
        let object = self.object(node);
        match self.holder(node).filter(|holder| self.added.bodies[*holder].is_some()) {
            Some(holder) => unity::place_in_body(&self.object(holder), &object, center, outline),
            None => unity::place_in_world(&object, center, outline),
        }
    }

    fn move_colliders(&mut self, under: usize) {
        let is_moved = |collider: &Attached| is_under(self.nodes, collider.node, under);
        for Attached { node, solid } in self.added.colliders.iter().copied().filter(is_moved).collect::<Vec<_>>() {
            if let Some((shape, center, outline)) = solid {
                self.stage.scene.shapes[shape].place = self.collider_place(node, center, outline);
            }
            if self.holder(node) != Some(node) {
                self.weigh_the_holder_of(node);
            }
        }
    }

    fn weigh_the_holder_of(&mut self, node: usize) {
        let Some((node, body)) = self.holder(node).and_then(|holder| Some((holder, self.added.bodies[holder]?))) else {
            return;
        };
        let mass = self.nodes[node].parts.iter().find_map(|part| match part {
            Part::Body(body) => Some(body.mass),
            _ => None,
        });
        let own = self.stage.scene.shapes.iter().filter(|shape| shape.body == Some(body));
        let balance = Balance::of(mass.unwrap_or(1.0), own.map(|shape| (&shape.form, shape.place)));
        let place = self.object(node).pose();
        self.stage.scene.bodies[body].weigh(&balance, &place);
    }

    fn add_joint(&mut self, node: usize, joint: &Joint) {
        let Some(body) = self.added.bodies[node] else { return };
        let other =
            joint.connected.map(|other| other as usize).and_then(|holder| Some((self.added.bodies[holder]?, holder)));
        let there = other.map(|(body, holder)| (body, self.object(holder)));
        self.stage.tie((body, &self.object(node)), there.as_ref().map(|(body, there)| (*body, there)), joint);
    }

    fn add_constant_forces(&mut self) {
        for (own, body) in self.nodes.iter().zip(&self.added.bodies) {
            let Some(body) = body else { continue };
            let forces = own.parts.iter().filter_map(|part| match part {
                Part::ConstantForce(force) => Some((*body, *force)),
                _ => None,
            });
            self.stage.constant_forces.extend(forces);
        }
    }
}

fn is_under(nodes: &[Node], node: usize, top: usize) -> bool {
    let parent = |node: &usize| nodes[*node].parent.map(|parent| parent as usize);
    std::iter::successors(Some(node), parent).any(|node| node == top)
}

fn local(own: &Node) -> Local {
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

fn descendants(nodes: &[Node], from: usize) -> Vec<usize> {
    let mut found = vec![];
    let mut open = vec![from];
    while let Some(node) = open.pop() {
        found.push(node);
        open.extend((0..nodes.len()).rev().filter(|child| nodes[*child].parent == Some(node as sf_maps::NodeId)));
    }
    found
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

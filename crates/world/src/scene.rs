use std::collections::HashMap;

use glam::Vec2;
use rapier2d::prelude::*;
use sf_maps::{Body, Collider, Combine, Explosion, Joint, Motion, Part, PhysicsSettings, Tree};

use crate::outline::{flat, flat_angle, flatten};
use crate::place::Place;

pub const HIDDEN_LAYER: u8 = 24;
const UNITY_TOP_SPIN: f32 = 7.0;
const CANNOT_RISE: u8 = 4;
const CANNOT_SLIDE: u8 = 8;
const CANNOT_TURN: u8 = 16;
const PLAYER_MARK: u64 = u64::MAX - 3;

pub type NodeId = usize;

pub struct Node {
    pub parent: Option<NodeId>,
    pub local: Place,
    pub active: bool,
    pub gone: bool,
    pub layer: u8,
    pub body: Option<RigidBodyHandle>,
    pub own_body: bool,
    pub colliders: Vec<Solid>,
    pub loose_when_released: bool,
    pub top_spin: f32,
    pub hides_below: bool,
    pub explosion: Option<Explosion>,
    pub hidden: bool,
}

#[derive(Clone, Copy)]
pub struct Solid {
    pub handle: ColliderHandle,
    enabled: bool,
}

pub struct Scene {
    pub physics: PhysicsWorld,
    pub nodes: Vec<Node>,
    layer_masks: Vec<u32>,
    by_body: HashMap<RigidBodyHandle, NodeId>,
    ground: RigidBodyHandle,
}

fn moves_itself(part: &Part) -> bool {
    matches!(
        part,
        Part::CodeAnimation(_)
            | Part::GhostPlatform { .. }
            | Part::Pillar { .. }
            | Part::Spin { .. }
            | Part::SteadyMove { .. }
            | Part::Treadmill
    )
}

impl Scene {
    pub fn new(settings: &PhysicsSettings) -> Self {
        let mut physics = PhysicsWorld::new();
        physics.gravity = Vec2::new(0.0, settings.gravity);
        physics.integration_parameters.dt = settings.step_seconds;
        let ground = physics.insert_body(RigidBodyBuilder::fixed());
        Self { physics, nodes: vec![], layer_masks: settings.layer_masks.clone(), by_body: HashMap::new(), ground }
    }

    pub fn groups(&self, layer: u8) -> InteractionGroups {
        let mask = self.layer_masks.get(layer as usize).copied().unwrap_or(u32::MAX);
        InteractionGroups::new(Group::from(1 << (layer % 32)), Group::from(mask), InteractionTestMode::And)
    }

    pub fn add(&mut self, tree: &Tree, root: Place) -> NodeId {
        let first = self.nodes.len();
        for node in &tree.nodes {
            let parent = node.parent.map(|parent| first + parent as usize);
            let part = |wanted: fn(&Part) -> bool| node.parts.iter().any(wanted);
            let shatters = part(|part| matches!(part, Part::Destructible(piece) if !piece.simple && !piece.event));
            let top_spin = node.parts.iter().find_map(|part| match part {
                Part::MaxAngularVelocity { radians_per_second } => Some(*radians_per_second),
                _ => None,
            });
            let local = if parent.is_none() { root.child(&Place::of(node)) } else { Place::of(node) };
            self.nodes.push(Node {
                parent,
                local,
                active: node.active,
                gone: false,
                layer: node.layer,
                body: None,
                own_body: false,
                colliders: vec![],
                loose_when_released: !shatters && !part(|part| matches!(part, Part::StaysKinematic)),
                top_spin: top_spin.unwrap_or(UNITY_TOP_SPIN),
                explosion: node.parts.iter().find_map(|part| match part {
                    Part::Explosion(explosion) => Some(*explosion),
                    _ => None,
                }),
                hides_below: part(|part| matches!(part, Part::HiddenBelowScreen)),
                hidden: false,
            });
        }
        for (offset, node) in tree.nodes.iter().enumerate() {
            self.add_body(first + offset, &node.parts);
        }
        for (offset, node) in tree.nodes.iter().enumerate() {
            for part in &node.parts {
                if let Part::Joint(joint) = part {
                    self.add_joint(first + offset, joint, joint.connected.map(|other| first + other as usize));
                }
            }
        }
        for node in first..self.nodes.len() {
            self.weigh(node);
            if !self.is_active(node) {
                self.refresh_colliders(node);
            }
        }
        first
    }

    fn add_body(&mut self, node: NodeId, parts: &[Part]) {
        let place = self.place(node);
        let (origin, angle) = (flat(place.position), flat_angle(&place));
        let body = parts.iter().find_map(|part| if let Part::Body(body) = part { Some(body) } else { None });
        let inherited = self.nodes[node].parent.and_then(|parent| self.nodes[parent].body);
        let handle = match body {
            Some(body) => Some(self.physics.insert_body(builder(body).translation(origin).rotation(angle))),
            None if parts.iter().any(moves_itself) => Some(
                self.physics
                    .insert_body(RigidBodyBuilder::kinematic_position_based().translation(origin).rotation(angle)),
            ),
            None => inherited,
        };
        self.nodes[node].body = handle;
        self.nodes[node].own_body = handle != inherited;
        if let Some(handle) = handle.filter(|_| self.nodes[node].own_body) {
            self.by_body.insert(handle, node);
        }
        for part in parts {
            if let Part::Collider(collider) = part
                && !collider.trigger
            {
                self.add_collider(node, &place, collider);
            }
        }
        if let (Some(body), Some(handle)) = (body, handle) {
            self.physics.bodies[handle].user_data = u128::from(body.mass.to_bits());
        }
    }

    fn add_collider(&mut self, node: NodeId, place: &Place, collider: &Collider) {
        let Some(flattened) = flatten(&collider.shape, place) else { return };
        let body = self.nodes[node].body;
        let (origin, turned) = body.map_or((Vec2::ZERO, 0.0), |body| {
            let body = &self.physics.bodies[body];
            (body.translation(), body.rotation().angle())
        });
        let Some(built) = flattened.outline.collider(origin, turned) else { return };
        let surface = collider.surface;
        let built = built
            .density(0.0)
            .friction(surface.dynamic_friction)
            .friction_combine_rule(combine(surface.friction_combine))
            .restitution(surface.bounciness)
            .restitution_combine_rule(combine(surface.bounce_combine))
            .collision_groups(self.groups(self.nodes[node].layer))
            .active_events(ActiveEvents::COLLISION_EVENTS)
            .active_collision_types(ActiveCollisionTypes::all())
            .enabled(collider.enabled)
            .user_data(u128::from(flattened.volume.to_bits()) << 64 | node as u128);
        let handle = self.physics.insert_collider(built, body);
        self.nodes[node].colliders.push(Solid { handle, enabled: collider.enabled });
    }

    /// Unity spreads a body's mass over its colliders by volume. The sum sits on the body because rapier drops the mass
    /// of a disabled collider, and a rock that turns its colliders off to fall would hang in the air.
    fn weigh(&mut self, node: NodeId) {
        let Some(handle) = self.nodes[node].body.filter(|_| self.nodes[node].own_body) else { return };
        let mass = f32::from_bits(self.physics.bodies[handle].user_data as u32);
        let colliders = self.physics.bodies[handle].colliders().to_vec();
        let volume = |collider: &ColliderHandle| {
            f32::from_bits((self.physics.colliders[*collider].user_data >> 64) as u32).max(f32::MIN_POSITIVE)
        };
        let volumes: Vec<f32> = colliders.iter().map(volume).collect();
        let total: f32 = volumes.iter().sum();
        let mut properties = MassProperties::default();
        for (collider, volume) in colliders.iter().zip(volumes) {
            let collider = &mut self.physics.colliders[*collider];
            collider.set_mass(mass * volume / total);
            let place = collider.position_wrt_parent().copied().unwrap_or(Pose::IDENTITY);
            properties += collider.mass_properties().transform_by(&place);
            collider.set_density(0.0);
        }
        if colliders.is_empty() {
            let round = MassProperties::from_ball(1.0, 0.5);
            properties = MassProperties::new(Vec2::ZERO, mass, round.principal_inertia() / round.mass() * mass);
        }
        self.physics.bodies[handle].set_additional_mass_properties(properties, true);
    }

    fn add_joint(&mut self, node: NodeId, joint: &Joint, other: Option<NodeId>) {
        let Some(own) = self.nodes[node].body else { return };
        let other = other.and_then(|other| self.nodes[other].body).unwrap_or(self.ground);
        let place = self.place(node);
        let anchor = flat(place.point(joint.anchor.into()));
        let local = |handle: RigidBodyHandle| self.physics.bodies[handle].position().inverse_transform_point(anchor);
        let mut hinge = RevoluteJointBuilder::new()
            .local_anchor1(local(other))
            .local_anchor2(local(own))
            .contacts_enabled(joint.collide_connected);
        if joint.angular[0] == Motion::Limited {
            let toward = (place.rotation * Vec3::from(joint.axis)).x;
            let [low, high] = joint.twist_limits.map(f32::to_radians);
            hinge = hinge.limits(if toward > 0.0 { [-high, -low] } else { [low, high] });
        }
        self.physics.insert_impulse_joint(other, own, hinge);
    }

    pub fn place(&self, node: NodeId) -> Place {
        let own = &self.nodes[node];
        own.parent.map_or(own.local, |parent| self.place(parent).child(&own.local))
    }

    pub fn explosion_of(&self, node: NodeId) -> Option<Explosion> {
        self.nodes[node].explosion
    }

    pub fn root(&self, node: NodeId) -> NodeId {
        self.nodes[node].parent.map_or(node, |parent| self.root(parent))
    }

    pub fn is_active(&self, node: NodeId) -> bool {
        let own = &self.nodes[node];
        own.active && !own.gone && own.parent.is_none_or(|parent| self.is_active(parent))
    }

    pub fn descendants(&self, node: NodeId) -> Vec<NodeId> {
        let mut found = vec![node];
        for (candidate, other) in self.nodes.iter().enumerate().skip(node + 1) {
            let Some(parent) = other.parent else { break };
            if found.contains(&parent) {
                found.push(candidate);
            }
        }
        found
    }

    pub fn node_of(&self, body: RigidBodyHandle) -> Option<NodeId> {
        self.by_body.get(&body).copied()
    }

    pub fn is_player(&self, collider: ColliderHandle) -> bool {
        self.physics.colliders.get(collider).is_some_and(|collider| collider.user_data as u64 >= PLAYER_MARK)
    }

    pub fn add_player(&mut self, slot: u8, at: Vec2, mass: f32) -> RigidBodyHandle {
        const FIRST_PLAYER_LAYER: u8 = 8;
        const RADIUS: f32 = 0.25;
        const FEET: Vec2 = Vec2::new(0.0, -0.95);
        const HEAD: Vec2 = Vec2::new(0.0, 0.65);
        let body =
            self.physics.insert_body(RigidBodyBuilder::dynamic().translation(at).lock_rotations().can_sleep(false));
        let collider = ColliderBuilder::capsule_from_endpoints(FEET, HEAD, RADIUS)
            .mass(mass)
            .collision_groups(self.groups(FIRST_PLAYER_LAYER + slot))
            .active_events(ActiveEvents::COLLISION_EVENTS)
            .active_collision_types(ActiveCollisionTypes::all())
            .user_data(u128::from(PLAYER_MARK + u64::from(slot)));
        self.physics.insert_collider(collider, Some(body));
        body
    }

    pub fn node_of_collider(&self, collider: ColliderHandle) -> Option<NodeId> {
        let id = self.physics.colliders.get(collider)?.user_data as u64 as usize;
        (id < self.nodes.len()).then_some(id)
    }

    pub fn body(&self, node: NodeId) -> Option<&RigidBody> {
        self.physics.bodies.get(self.nodes[node].body?)
    }

    pub fn body_mut(&mut self, node: NodeId) -> Option<&mut RigidBody> {
        self.physics.bodies.get_mut(self.nodes[node].body?)
    }

    pub fn set_active(&mut self, node: NodeId, on: bool) {
        self.nodes[node].active = on;
        for node in self.descendants(node) {
            self.refresh_colliders(node);
        }
    }

    fn refresh_colliders(&mut self, node: NodeId) {
        let on = self.is_active(node);
        for solid in &self.nodes[node].colliders {
            self.physics.colliders[solid.handle].set_enabled(on && solid.enabled);
        }
        if self.nodes[node].own_body
            && let Some(body) = self.body_mut(node)
        {
            body.set_enabled(on);
        }
    }

    pub fn enable_colliders(&mut self, root: NodeId, on: bool) {
        for node in self.descendants(root) {
            let active = self.is_active(node);
            for solid in &mut self.nodes[node].colliders {
                solid.enabled = on;
                self.physics.colliders[solid.handle].set_enabled(on && active);
            }
        }
    }

    pub fn set_layer(&mut self, node: NodeId, layer: u8) {
        let groups = self.groups(layer);
        for solid in &self.nodes[node].colliders {
            self.physics.colliders[solid.handle].set_collision_groups(groups);
        }
    }

    pub fn set_loose(&mut self, node: NodeId, loose: bool) {
        let kind = if loose { RigidBodyType::Dynamic } else { RigidBodyType::KinematicPositionBased };
        if let Some(body) = self.body_mut(node) {
            body.set_body_type(kind, true);
        }
    }

    pub fn is_loose(&self, node: NodeId) -> bool {
        self.body(node).is_some_and(RigidBody::is_dynamic)
    }

    pub fn cut_joints(&mut self, node: NodeId) {
        let Some(body) = self.nodes[node].body else { return };
        let joints: Vec<_> =
            self.physics.impulse_joints_with(body).map(|(_, owner, handle, _)| (handle, owner)).collect();
        for (joint, owner) in joints {
            if owner == body {
                self.physics.remove_impulse_joint(joint);
            }
        }
    }

    pub fn remove(&mut self, root: NodeId) {
        for node in self.descendants(root) {
            self.nodes[node].gone = true;
            if let Some(body) = self.nodes[node].body.take().filter(|_| self.nodes[node].own_body) {
                self.by_body.remove(&body);
                self.physics.remove_body_with_colliders(body, true);
            }
            for solid in std::mem::take(&mut self.nodes[node].colliders) {
                self.physics.remove_collider(solid.handle);
            }
        }
    }

    pub fn pose(&self, node: NodeId) -> (Vec2, f32) {
        if let Some(body) = self.body(node).filter(|_| self.nodes[node].own_body) {
            return (body.translation(), body.rotation().angle());
        }
        let place = self.place(node);
        (flat(place.position), flat_angle(&place))
    }

    pub fn carry(&mut self, root: NodeId) {
        for node in self.descendants(root) {
            if !self.nodes[node].own_body {
                continue;
            }
            let place = self.place(node);
            let (target, angle) = (flat(place.position), flat_angle(&place));
            if let Some(body) = self.body_mut(node).filter(|body| body.is_kinematic()) {
                body.set_next_kinematic_translation(target);
                body.set_next_kinematic_rotation(Rotation::new(angle));
            }
        }
    }
}

fn builder(body: &Body) -> RigidBodyBuilder {
    RigidBodyBuilder::kinematic_position_based()
        .linear_damping(body.drag)
        .angular_damping(body.angular_drag)
        .gravity_scale(if body.gravity { 1.0 } else { 0.0 })
        .locked_axes(locked(body.constraints))
}

fn locked(constraints: u8) -> LockedAxes {
    let mut axes = LockedAxes::empty();
    for (flag, axis) in [
        (CANNOT_TURN, LockedAxes::ROTATION_LOCKED),
        (CANNOT_RISE, LockedAxes::TRANSLATION_LOCKED_Y),
        (CANNOT_SLIDE, LockedAxes::TRANSLATION_LOCKED_X),
    ] {
        axes.set(axis, constraints & flag != 0);
    }
    axes
}

fn combine(rule: Combine) -> CoefficientCombineRule {
    match rule {
        Combine::Average => CoefficientCombineRule::Average,
        Combine::Multiply => CoefficientCombineRule::Multiply,
        Combine::Minimum => CoefficientCombineRule::Min,
        Combine::Maximum => CoefficientCombineRule::Max,
    }
}

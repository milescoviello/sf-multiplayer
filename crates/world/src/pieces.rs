use glam::Vec2;
use rapier2d::prelude::ColliderHandle;
use sf_maps::{Destructible, Explosion};
use sf_protocol::wire::{Reader, Writer};
use sf_protocol::{MsgType, channel};

use crate::behaviour::push;
use crate::scene::NodeId;
use crate::world::{Event, World};

const HEAVY: f32 = 300.0;
const VERY_HEAVY: f32 = 1000.0;
const HUNDREDTHS: f32 = 100.0;
const HELD_FAST: f32 = 999.0;

pub struct Piece {
    node: NodeId,
    first: NodeId,
    makeup: Destructible,
    reported: bool,
}

impl Piece {
    pub fn new(node: NodeId, first: NodeId, makeup: Destructible) -> Self {
        Self { node, first, makeup, reported: false }
    }

    pub fn is_at(&self, node: NodeId) -> bool {
        self.node == node
    }
}

impl World {
    pub(crate) fn rename_piece(&mut self, first: NodeId, index: u16) {
        let found = self.pieces.extract_if(|_, piece| piece.first == first).next();
        if let Some((_, mut piece)) = found {
            piece.makeup.index = index;
            self.pieces.insert(index, piece);
        }
    }

    /// Players are left out: each player's own game reports what that player breaks.
    pub(crate) fn hit_piece(&mut self, node: NodeId, by: ColliderHandle, speed: Vec2) {
        let Some(index) = self.pieces.values().find(|piece| piece.node == node).map(|piece| piece.makeup.index) else {
            return;
        };
        let weight = self
            .scene
            .node_of_collider(by)
            .and_then(|other| self.scene.body(other))
            .map_or(0.0, |body| if body.is_dynamic() { body.mass() } else { 0.0 });
        let multiplier = match weight {
            weight if weight > VERY_HEAVY => 50.0,
            weight if weight > HEAVY => 10.0,
            _ => 1.0,
        };
        self.strain(index, speed * 0.1, multiplier);
    }

    pub(crate) fn tear(&mut self, node: NodeId, toward: Vec2) {
        let Some(piece) = self.pieces.values().find(|piece| piece.node == node) else { return };
        let (index, force) = (piece.makeup.index, toward * (piece.makeup.threshold + 1.0));
        if !self.scene.is_loose(node) {
            self.strain(index, force, 1.0);
        }
        self.scene.enable_colliders(node, false);
    }

    pub(crate) fn strain(&mut self, index: u16, force: Vec2, multiplier: f32) {
        let Some(piece) = self.pieces.get(&index).filter(|piece| !piece.reported) else { return };
        let held = !self.scene.is_loose(piece.node);
        let strength = force.length() * multiplier;
        let yields_at_once = (piece.makeup.simple || piece.makeup.event) && strength > piece.makeup.threshold;
        let multiplier = if yields_at_once || held { multiplier } else { multiplier * 2.0 };
        if !yields_at_once && force.length() * multiplier <= piece.makeup.threshold {
            return;
        }
        if let Some(piece) = self.pieces.get_mut(&index) {
            piece.reported = true;
        }
        let mut body = Writer::with_capacity(10);
        body.u16(index).i16((force.y * HUNDREDTHS) as i16).i16((force.x * HUNDREDTHS) as i16).f32(multiplier);
        let kind = MsgType::OBJECT_DESTRUCTION_COLLISION;
        self.events.push(Event { kind, channel: channel::OBJECT_EVENT, body: body.finish() });
        self.break_piece(index, force, multiplier);
    }

    pub fn destroy(&mut self, kind: MsgType, body: &[u8]) {
        let mut reader = Reader::new(body);
        let Some(index) = reader.u16() else { return };
        match kind {
            MsgType::OBJECT_SIMPLE_DESTRUCTION => self.take_apart(index),
            MsgType::OBJECT_INVOKE_DESTRUCTION_EVENT => self.set_off(index),
            _ => {
                let (Some(y), Some(z), Some(multiplier)) = (reader.i16(), reader.i16(), reader.f32()) else { return };
                if multiplier.is_finite() {
                    let force = Vec2::new(f32::from(z), f32::from(y)) / HUNDREDTHS;
                    self.break_piece(index, force, multiplier);
                }
            }
        }
    }

    fn take_apart(&mut self, index: u16) {
        let Some(node) = self.pieces.get(&index).map(|piece| piece.node) else { return };
        for node in self.scene.descendants(node) {
            self.scene.cut_joints(node);
        }
        self.scene.enable_colliders(node, false);
    }

    fn set_off(&mut self, index: u16) {
        let Some(piece) = self.pieces.get(&index) else { return };
        let (first, calls) = (piece.first, piece.makeup.calls.clone());
        for call in calls {
            self.perform(first, &call);
        }
    }

    fn break_piece(&mut self, index: u16, force: Vec2, multiplier: f32) {
        let Some(piece) = self.pieces.get(&index) else { return };
        let (node, threshold) = (piece.node, piece.makeup.threshold);
        let strength = force.length() * multiplier;
        if piece.makeup.simple || piece.makeup.event {
            let simple = piece.makeup.simple;
            if strength > threshold {
                if simple { self.take_apart(index) } else { self.set_off(index) }
            }
            return;
        }
        let damped = if self.scene.is_loose(node) { 0.8 } else { 1.0 };
        if strength * damped > threshold {
            self.shatter(node, force, force.length() / threshold * multiplier * damped);
        }
    }

    fn shatter(&mut self, node: NodeId, force: Vec2, reach: f32) {
        let center = self.center(node);
        let siblings = self.scene.nodes[node].parent.map(|parent| self.scene.descendants(parent)).unwrap_or_default();
        for other in siblings {
            if other == node || !self.scene.nodes[other].own_body || self.scene.nodes[other].gone {
                continue;
            }
            let distance = self.center(other).distance(center);
            if distance < reach {
                self.scene.set_loose(other, true);
                push(&mut self.scene, other, force * (1.0 - distance / reach) * 300.0);
            }
        }
        self.scene.set_loose(node, true);
    }

    fn center(&self, node: NodeId) -> Vec2 {
        self.scene.body(node).map_or(Vec2::ZERO, rapier2d::prelude::RigidBody::center_of_mass)
    }

    pub(crate) fn explode(&mut self, center: Vec2, explosion: &Explosion, source: Option<NodeId>) {
        const LIFT: f32 = 1.0;
        let reached: Vec<_> = self
            .scene
            .physics
            .all_colliders()
            .filter(|(_, collider)| collider.is_enabled())
            .filter_map(|(handle, collider)| {
                let near = collider.shape().project_point(collider.position(), center, true);
                let distance = if near.is_inside { 0.0 } else { near.point.distance(center) };
                let body = collider.parent()?;
                (distance < explosion.radius).then_some((body, handle, distance))
            })
            .collect();
        for (handle, collider, distance) in reached {
            let own_root = source.map(|source| self.scene.root(source));
            let Some(node) = self.scene.node_of(handle) else { continue };
            if own_root == Some(self.scene.root(node)) {
                continue;
            }
            let below = center - Vec2::Y * LIFT;
            let position = *self.scene.physics.colliders[collider].position();
            let nearest = self.scene.physics.colliders[collider].shape().project_point(&position, below, true).point;
            let Some(body) = self.scene.body_mut(node) else { continue };
            let middle = body.center_of_mass();
            if body.is_dynamic() {
                let share = 1.0 - distance / explosion.radius;
                let toward = (middle - below).normalize_or_zero() * share;
                let weight = (body.mass() / 500.0).clamp(0.01, 1.0);
                body.apply_impulse_at_point(
                    toward * (explosion.object_force + explosion.force) * weight,
                    nearest,
                    true,
                );
                body.set_linvel(body.linvel() + toward * explosion.object_velocity, true);
                if explosion.stops_motion {
                    body.set_linvel(Vec2::ZERO, true);
                    body.set_angvel(0.0, true);
                    body.set_linear_damping(HELD_FAST);
                    body.set_angular_damping(HELD_FAST);
                }
            }
            if let Some(index) = self.pieces.values().find(|piece| piece.node == node).map(|piece| piece.makeup.index) {
                self.strain(index, (middle - center).normalize_or_zero() * explosion.damage * 5.0, 1.0);
            }
        }
    }
}

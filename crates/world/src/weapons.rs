use glam::{Quat, Vec2, Vec3};
use rapier2d::prelude::{QueryFilter, Ray};
use sf_maps::{Part, Tree};
use sf_protocol::wire::{Reader, Writer};
use sf_protocol::{MsgType, channel};

use crate::behaviour::{Behaviour, accelerate};
use crate::place::Place;
use crate::scene::NodeId;
use crate::world::{Event, World};

const UPDATES_PER_SECOND: f32 = 5.0;
const HUNDREDTHS: f32 = 100.0;
const NEVER: f32 = f32::MAX;
const HOVER_HEIGHT: f32 = 1.0;

pub struct MapWeapon {
    y: f32,
    z: f32,
    weapon: u16,
    object: u16,
    stays: bool,
}

pub struct WeaponCopy {
    node: NodeId,
    weapon: Option<u16>,
    up_force: f32,
    since_update: f32,
    was_moving: bool,
}

impl WeaponCopy {
    pub fn plain(node: NodeId) -> Self {
        Self { node, weapon: None, up_force: 0.0, since_update: 0.0, was_moving: true }
    }
}

impl World {
    pub(crate) fn register_map_weapons(&mut self, tree: &Tree) {
        for (node, parts) in tree.nodes.iter().map(|node| &node.parts).enumerate() {
            for part in parts {
                if let Part::WeaponPickup { fly_up_after, unending, .. } = part
                    && *fly_up_after >= NEVER
                {
                    let (weapon, object) = (self.weapon_ids.next(), self.object_ids.next_from_the_end());
                    let at = self.scene.place(node).position;
                    self.weapons_on_ground.insert(weapon);
                    self.map_weapons.push(MapWeapon { y: at.y, z: at.z, weapon, object, stays: *unending });
                }
            }
        }
    }

    pub fn ground_weapons(&self) -> Option<Vec<u8>> {
        let left: Vec<_> =
            self.map_weapons.iter().filter(|weapon| self.weapons_on_ground.contains(&weapon.weapon)).collect();
        if left.is_empty() {
            return None;
        }
        let mut out = Writer::with_capacity(2 + left.len() * 12);
        out.u16(left.len() as u16);
        for weapon in left {
            out.f32(weapon.y).f32(weapon.z).u16(weapon.weapon).u16(weapon.object);
        }
        Some(out.finish())
    }

    fn new_weapon(&mut self) -> (u16, u16) {
        let (weapon, object) = (self.weapon_ids.next(), self.object_ids.next());
        self.weapons_on_ground.insert(weapon);
        (weapon, object)
    }

    pub fn spawn_weapon(&mut self, id: u8, [y, z]: [f32; 2], as_present: bool) -> Vec<u8> {
        let (weapon, object) = self.new_weapon();
        let (y, z) = (y as i8, z as i8);
        self.copy_weapon(id, Vec3::new(0.0, y.into(), z.into()), Quat::IDENTITY, weapon, object);
        let mut out = Writer::with_capacity(8);
        out.u8(id).i8(y).i8(z).u16(weapon).u16(object).u8(u8::from(as_present));
        out.finish()
    }

    fn copy_weapon(&mut self, id: u8, at: Vec3, rotation: Quat, weapon: u16, object: u16) -> Option<NodeId> {
        let pack = self.pack.clone();
        let tree = &pack.weapons.iter().find(|weapon| weapon.id == id)?.drop;
        let original = Place::of(tree.nodes.first()?);
        let turned = rotation * original.rotation.inverse();
        let root = Place { position: at - turned * original.position, rotation: turned, scale: Vec3::ONE };
        let first = self.add_tree(tree, root, Vec3::ZERO);
        self.release(first);
        let up_force = tree.nodes[0].parts.iter().find_map(|part| match part {
            Part::WeaponPickup { up_force, .. } => Some(*up_force),
            _ => None,
        });
        let copy = WeaponCopy { weapon: Some(weapon), up_force: up_force.unwrap_or(0.0), ..WeaponCopy::plain(first) };
        self.weapon_copies.insert(object, copy);
        Some(first)
    }

    pub fn take_weapon(&mut self, weapon: u16) -> bool {
        if self.map_weapons.iter().any(|on_map| on_map.weapon == weapon && on_map.stays) {
            return true;
        }
        if !self.weapons_on_ground.remove(&weapon) {
            return false;
        }
        let taken = self.weapon_copies.extract_if(|_, copy| copy.weapon == Some(weapon));
        for (_, copy) in taken.collect::<Vec<_>>() {
            self.scene.remove(copy.node);
        }
        true
    }

    pub fn drop_weapon(&mut self, _slot: u8, request: &[u8]) -> Vec<u8> {
        const LEAP: f32 = 25.0;
        const TUMBLE: f32 = 50.0;
        const TOP_SPIN: f32 = 100.0;
        let (weapon, object) = self.new_weapon();
        let mut reader = Reader::new(request);
        let fields = (reader.u8(), reader.i16(), reader.i16(), reader.i8(), reader.i8());
        if let (Some(number), Some(y), Some(z), Some(toward_y), Some(toward_z)) = fields {
            let at = Vec3::new(0.0, f32::from(y), f32::from(z)) / HUNDREDTHS;
            let toward = Vec3::new(0.0, f32::from(toward_y), f32::from(toward_z)).normalize_or(Vec3::Z);
            let rotation = Quat::from_rotation_arc(Vec3::Z, toward);
            let copy = self.copy_weapon(number.wrapping_sub(1), at, rotation, weapon, object);
            if let Some(node) = copy {
                let hangs = |kind: &Behaviour| matches!(kind, Behaviour::ConstantForce { .. });
                self.behaviours.retain(|attached| attached.node != node || !hangs(&attached.kind));
                self.scene.nodes[node].top_spin = TOP_SPIN;
                accelerate(&mut self.scene, node, Vec2::Y * LEAP);
                if let Some(body) = self.scene.body_mut(node) {
                    body.set_angvel(-TUMBLE, true);
                }
            }
        }
        with_ids(request, weapon, object)
    }

    /// Without a copy here: a throw is a hit attempt in the thrower's own game, and a copy that starts one ping later
    /// would drag it off its line.
    pub fn throw_weapon(&mut self, _slot: u8, request: &[u8]) -> Vec<u8> {
        let (weapon, object) = self.new_weapon();
        with_ids(request, weapon, object)
    }

    pub(crate) fn tick_weapon_copies(&mut self, seconds: f32) {
        self.weapon_copies.retain(|_, copy| !self.scene.nodes[copy.node].gone);
        let mut copies = std::mem::take(&mut self.weapon_copies);
        for (object, copy) in &mut copies {
            self.hover(copy, seconds);
            copy.since_update += seconds;
            if copy.since_update < 1.0 / UPDATES_PER_SECOND {
                continue;
            }
            copy.since_update = 0.0;
            let moving = self.scene.body(copy.node).is_some_and(|body| body.is_dynamic() && body.is_moving());
            let is_snake = self
                .behaviours
                .iter()
                .any(|attached| attached.node == copy.node && matches!(attached.kind, Behaviour::Snake(_)));
            if (moving || copy.was_moving) && !is_snake {
                let (place, angle) = self.scene.pose(copy.node);
                let mut body = Writer::with_capacity(10);
                body.u16(*object);
                for value in [place.y, place.x, angle.cos(), -angle.sin()] {
                    body.i16((value * HUNDREDTHS) as i16);
                }
                let kind = MsgType::OBJECT_UPDATE;
                self.events.push(Event { kind, channel: channel::OBJECT_UPDATE, body: body.finish() });
            }
            copy.was_moving = moving;
        }
        self.weapon_copies = copies;
    }

    fn hover(&mut self, copy: &WeaponCopy, seconds: f32) {
        if copy.up_force == 0.0 || !self.scene.is_loose(copy.node) {
            return;
        }
        let (place, _) = self.scene.pose(copy.node);
        let body = self.scene.nodes[copy.node].body;
        let filter = body.map_or(QueryFilter::default(), |body| QueryFilter::default().exclude_rigid_body(body));
        let below = self.scene.physics.cast_ray(&Ray::new(place, -Vec2::Y), HOVER_HEIGHT, true, filter);
        if let Some((_, distance)) = below {
            let lift = 60.0 * copy.up_force / distance.max(0.05) * seconds * seconds;
            accelerate(&mut self.scene, copy.node, Vec2::Y * lift);
        }
    }
}

fn with_ids(request: &[u8], weapon: u16, object: u16) -> Vec<u8> {
    let mut out = Writer::with_capacity(request.len() + 4);
    out.bytes(request).u16(weapon).u16(object);
    out.finish()
}

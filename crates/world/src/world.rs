use std::collections::HashSet;
use std::sync::Arc;

use sf_maps::{GameMap, MapPack, Part};
use sf_protocol::MsgType;
use sf_protocol::wire::Writer;

use crate::ids::Ids;
use crate::place::{Place, places};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Event {
    pub kind: MsgType,
    pub channel: u8,
    pub body: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ObjectState {
    pub index: u16,
    pub y: f32,
    pub z: f32,
    pub up_y: f32,
    pub up_z: f32,
}

impl ObjectState {
    /// The game reads a tilt past a quarter turn as a half turn about every axis.
    pub fn euler_z(&self) -> f32 {
        if self.up_y < 0.0 { 180.0 } else { 0.0 }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct PlatformState {
    pub key: [f32; 2],
    pub position: [f32; 3],
    pub state: Vec<u8>,
}

pub struct World {
    pack: Arc<MapPack>,
    map: Option<usize>,
    random: fastrand::Rng,
    weapon_ids: Ids,
    object_ids: Ids,
    weapons_on_ground: HashSet<u16>,
    map_weapons: Vec<MapWeapon>,
    events: Vec<Event>,
}

struct MapWeapon {
    y: f32,
    z: f32,
    weapon: u16,
    object: u16,
    stays: bool,
}

impl World {
    pub fn new(pack: Arc<MapPack>, random: fastrand::Rng) -> Self {
        Self {
            pack,
            map: None,
            random,
            weapon_ids: Ids::default(),
            object_ids: Ids::default(),
            weapons_on_ground: HashSet::new(),
            map_weapons: vec![],
            events: vec![],
        }
    }

    fn map(&self) -> Option<&GameMap> {
        self.map.map(|index| &self.pack.maps[index])
    }

    pub fn load(&mut self, scene: u32) {
        self.unload();
        self.map = self.pack.maps.iter().position(|map| map.scene == scene);
        self.register_map_objects();
    }

    /// The scene file keeps every map 40 units to the side; the game slides its root to the origin.
    fn register_map_objects(&mut self) {
        const NEVER: f32 = f32::MAX;
        const NO_INDEX: u16 = u16::MAX;
        let pack = self.pack.clone();
        let Some(map) = self.map.map(|index| &pack.maps[index]) else { return };
        let offset = map.tree.nodes.first().map_or(Place::ORIGIN, Place::of);
        let places = places(&map.tree, Place { position: -offset.position, ..Place::ORIGIN });
        let parts =
            || map.tree.nodes.iter().zip(&places).flat_map(|(node, at)| node.parts.iter().map(move |part| (part, at)));
        for (part, _) in parts() {
            if let Part::Synced(sf_maps::Synced { index, .. }) | Part::Destructible(sf_maps::Destructible { index, .. }) =
                part
                && *index != NO_INDEX
            {
                self.object_ids.reserve(*index);
            }
        }
        for (part, at) in parts() {
            if let Part::WeaponPickup { fly_up_after, unending, .. } = part
                && *fly_up_after >= NEVER
            {
                let (weapon, object) = (self.weapon_ids.next(), self.object_ids.next_from_the_end());
                self.weapons_on_ground.insert(weapon);
                let (y, z) = (at.position.y, at.position.z);
                self.map_weapons.push(MapWeapon { y, z, weapon, object, stays: *unending });
            }
        }
    }

    pub fn unload(&mut self) {
        *self = Self::new(self.pack.clone(), self.random.fork());
    }

    pub fn start_fight(&mut self) {}

    pub fn advance(&mut self, _seconds: f64) {}

    pub fn take_events(&mut self) -> Vec<Event> {
        std::mem::take(&mut self.events)
    }

    pub fn has_no_weapon_drops(&self) -> bool {
        self.map().is_some_and(|map| map.no_weapon_drops)
    }

    pub fn extra_weapon_delay(&self) -> f64 {
        self.map().map_or(0.0, |map| f64::from(map.extra_weapon_delay))
    }

    pub fn move_player(&mut self, _slot: u8, _position: [f32; 2]) {}

    pub fn remove_player(&mut self, _slot: u8) {}

    pub fn push(&mut self, _object: u16, _part: u8, _impulse: [f32; 2]) {}

    pub fn destroy(&mut self, _kind: MsgType, _body: &[u8]) {}

    pub fn spawn_object(&mut self, _body: &[u8]) {}

    pub fn object_state(&self, _object: u16) -> Option<Vec<u8>> {
        None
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

    pub fn map_infos(&self) -> Vec<Vec<u8>> {
        vec![]
    }

    pub fn objects(&mut self, _full: bool) -> Vec<ObjectState> {
        vec![]
    }

    pub fn platforms(&self) -> Vec<PlatformState> {
        vec![]
    }

    fn new_weapon(&mut self) -> (u16, u16) {
        let (weapon, object) = (self.weapon_ids.next(), self.object_ids.next());
        self.weapons_on_ground.insert(weapon);
        (weapon, object)
    }

    pub fn spawn_weapon(&mut self, id: u8, [y, z]: [f32; 2], as_present: bool) -> Vec<u8> {
        let (weapon, object) = self.new_weapon();
        let mut out = Writer::with_capacity(8);
        out.u8(id).i8(y as i8).i8(z as i8).u16(weapon).u16(object).u8(u8::from(as_present));
        out.finish()
    }

    pub fn take_weapon(&mut self, weapon: u16) -> bool {
        if self.map_weapons.iter().any(|on_map| on_map.weapon == weapon && on_map.stays) {
            return true;
        }
        self.weapons_on_ground.remove(&weapon)
    }

    pub fn drop_weapon(&mut self, _slot: u8, request: &[u8]) -> Vec<u8> {
        let (weapon, object) = self.new_weapon();
        let mut out = Writer::with_capacity(request.len() + 4);
        out.bytes(request).u16(weapon).u16(object);
        out.finish()
    }

    pub fn throw_weapon(&mut self, slot: u8, request: &[u8]) -> Vec<u8> {
        self.drop_weapon(slot, request)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sf_maps::{Node, Synced, Tree};

    fn node(parent: Option<u32>, position: [f32; 3], parts: Vec<Part>) -> Node {
        let (rotation, scale) = ([0.0, 0.0, 0.0, 1.0], [1.0, 2.0, 2.0]);
        Node { name: "Node".into(), parent, active: true, layer: 0, position, rotation, scale, parts }
    }

    #[test]
    fn map_weapons_are_announced_where_they_end_up_with_free_ids() {
        let weapon = |unending| Part::WeaponPickup { id: 3, up_force: 0.0, fly_up_after: f32::MAX, unending };
        let synced = Synced {
            index: 1,
            send_rate: 5.0,
            sync_rotation: true,
            only_initial_state: false,
            stops_when_kinematic: false,
        };
        let nodes = vec![
            node(None, [0.0, 0.0, -40.0], vec![Part::Synced(synced)]),
            node(Some(0), [0.0, 1.5, 2.0], vec![weapon(false)]),
            node(Some(0), [0.0, -1.0, 0.0], vec![weapon(true)]),
        ];
        let map = GameMap { scene: 9, tree: Tree { nodes, ..Tree::default() }, ..GameMap::default() };
        let pack = Arc::new(MapPack { maps: vec![map], ..MapPack::default() });
        let mut world = World::new(pack, fastrand::Rng::with_seed(1));
        world.load(9);

        let mut expected = Writer::default();
        expected.u16(2).f32(3.0).f32(4.0).u16(0).u16(65_534).f32(-2.0).f32(0.0).u16(1).u16(65_533);
        assert_eq!(world.ground_weapons(), Some(expected.finish()));
        let drop = world.spawn_weapon(7, [11.0, -3.9], false);
        assert_eq!(drop, [7, 11, 253, 2, 0, 3, 0, 0], "object ids go on after the three in use");
        assert!(world.take_weapon(0) && !world.take_weapon(0));
        assert!(world.take_weapon(1) && world.take_weapon(1), "an unending weapon can be taken again");
        assert_eq!(world.ground_weapons().unwrap()[0], 1);
        world.unload();
        assert_eq!(world.ground_weapons(), None);
    }
}

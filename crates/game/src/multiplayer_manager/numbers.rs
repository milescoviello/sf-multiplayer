use sf_physics::BodyId;

use super::MultiplayerManager;

const FIRST_FROM_THE_END: u16 = 65_534;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Shared {
    Default,
    Destroyed,
    Loose(BodyId),
    Part(usize),
    Level(u64, usize),
    Device(u64),
}

impl Shared {
    pub fn is_there(self) -> bool {
        !matches!(self, Self::Default | Self::Destroyed)
    }
}

/// The game goes through its lists in the order of .NET: what is added takes the place that became free last.
#[derive(Clone, Debug)]
pub struct Dictionary<K, V> {
    places: Vec<Option<(K, V)>>,
    free: Vec<usize>,
}

impl<K, V> Default for Dictionary<K, V> {
    fn default() -> Self {
        Self { places: vec![], free: vec![] }
    }
}

impl<K: Copy + PartialEq, V: Copy> Dictionary<K, V> {
    pub fn get(&self, key: K) -> Option<V> {
        self.iter().find(|(own, _)| *own == key).map(|(_, value)| value)
    }

    pub fn set(&mut self, key: K, value: V) -> Option<V> {
        let before = self.remove(key);
        let place = self.free.pop().unwrap_or(self.places.len());
        if place == self.places.len() {
            self.places.push(None);
        }
        self.places[place] = Some((key, value));
        before
    }

    pub fn values_mut(&mut self) -> impl Iterator<Item = &mut V> {
        self.places.iter_mut().flatten().map(|(_, value)| value)
    }

    pub fn remove(&mut self, key: K) -> Option<V> {
        let place = self.places.iter().position(|place| place.is_some_and(|(own, _)| own == key))?;
        self.free.push(place);
        self.places[place].take().map(|(_, value)| value)
    }

    pub fn iter(&self) -> impl Iterator<Item = (K, V)> {
        self.places.iter().flatten().copied()
    }

    pub fn len(&self) -> usize {
        self.places.len() - self.free.len()
    }

    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    pub fn clear(&mut self) {
        self.places.clear();
        self.free.clear();
    }
}

fn next_free(all: &Dictionary<u16, Shared>, begin_from_end: bool) -> u16 {
    let mut number = if begin_from_end { FIRST_FROM_THE_END } else { all.len() as u16 };
    while all.get(number).is_some() {
        number = if begin_from_end { number.wrapping_sub(1) } else { number.wrapping_add(1) };
    }
    number
}

impl MultiplayerManager {
    pub fn get_synced_object(&self, network_index: u16) -> Option<Shared> {
        self.spawned_syncable_objects.get(network_index)
    }

    pub fn get_next_weapon_spawn_id(&mut self, begin_from_end: bool) -> u16 {
        let number = next_free(&self.spawned_weapons, begin_from_end);
        self.spawned_weapons.set(number, Shared::Default);
        number
    }

    pub fn get_next_syncable_object_spawn_id(&mut self, begin_from_end: bool) -> u16 {
        let number = next_free(&self.spawned_syncable_objects, begin_from_end);
        self.spawned_syncable_objects.set(number, Shared::Default);
        number
    }

    pub fn get_next_runtime_destructible_piece_spawn_id(&self) -> Option<u16> {
        (0..u16::MAX).find(|number| self.destructible_pieces_runtime.get(*number).is_none())
    }

    pub fn add_pre_spawned_weapon(&mut self, position: [f32; 2], weapon: Shared) {
        if let Shared::Loose(own) | Shared::Part(own) = weapon {
            self.temp_pre_spawned_weapons.push((own, position));
        }
    }

    pub fn spawned_weapon_objects(&self) -> Vec<Shared> {
        let on_the_ground = self.temp_pre_spawned_weapons.iter().map(|(node, _)| Shared::Part(*node));
        on_the_ground.chain(self.spawned_weapons.iter().map(|(_, weapon)| weapon)).collect()
    }

    pub fn add_map_data_object(&mut self, position: [f32; 2], node: usize) {
        self.map_data_objects.push((node, position));
    }

    pub fn map_data_objects(&self) -> &[(usize, [f32; 2])] {
        &self.map_data_objects
    }

    pub(super) fn get_object_to_sync(&self, position: [f32; 2]) -> Option<usize> {
        let is_there = |own: &[f32; 2]| own.map(f32::to_bits) == position.map(f32::to_bits);
        self.map_data_objects.iter().find(|(_, own)| is_there(own)).map(|(node, _)| *node)
    }

    pub fn add_syncable_object(&mut self, index: u16, sync_object: Shared) -> Option<Shared> {
        let before = self.spawned_syncable_objects.set(index, sync_object);
        before.filter(|before| (self.is_on_sockets || *before != sync_object) && before.is_there())
    }

    pub fn add_destructible_piece(&mut self, [y, z]: [f32; 2], piece: usize) -> Option<usize> {
        self.destructible_pieces.set([y.to_bits(), z.to_bits()], piece)
    }

    pub fn add_runtime_destructible_piece(&mut self, index: u16, piece: usize) -> Option<usize> {
        self.destructible_pieces_runtime.set(index, piece)
    }

    pub fn clear_weapons(&mut self) {
        self.spawned_weapons.clear();
        self.temp_pre_spawned_weapons.clear();
    }

    pub fn clear_syncable_objects(&mut self) {
        self.spawned_syncable_objects.clear();
    }

    pub fn clear_destructible_pieces(&mut self) {
        self.destructible_pieces.clear();
        self.destructible_pieces_runtime.clear();
    }

    pub fn clear_map_data_objects(&mut self) {
        self.map_data_objects.clear();
    }
}

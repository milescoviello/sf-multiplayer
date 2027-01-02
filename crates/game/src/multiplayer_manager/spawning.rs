use sf_physics::math::Vec3;
use sf_protocol::MsgType;
use sf_protocol::wire::Writer;

use super::MultiplayerManager;
use super::numbers::Shared;
use crate::binary_reader::BinaryReader;
use crate::callback::Thrown;
use crate::p2p_package_handler::Way;

const WITHOUT_A_TURN: Vec3 = Vec3::ZERO;

/// `Landfall.Network.Sockets` has a copy of its own with the same numbers in the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct SpawnableObjectType(pub(super) u8);

impl SpawnableObjectType {
    pub(super) const WEAPON: Self = Self(1);
    pub(super) const SHALL_SYNC_POSITION: Self = Self(2);

    pub(super) fn has_flag(self, flag: Self) -> bool {
        self.0 & flag.0 == flag.0
    }

    fn of(is_a_weapon: bool, sync_position: bool) -> Self {
        let bits = |is_set: bool, flag: Self| u8::from(is_set) * flag.0;
        Self(bits(is_a_weapon, Self::WEAPON) | bits(sync_position, Self::SHALL_SYNC_POSITION))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NetworkSpawnable {
    pub name: String,
    pub is_a_weapon: bool,
}

fn vector(data: &mut Writer, Vec3 { x, y, z }: Vec3) {
    data.f32(x).f32(y).f32(z);
}

impl MultiplayerManager {
    fn with_new_numbers(&mut self, data: &[u8]) -> Vec<u8> {
        let mut numbered = Writer::default();
        numbered.bytes(data);
        numbered.u16(self.get_next_weapon_spawn_id(false));
        numbered.u16(self.get_next_syncable_object_spawn_id(false));
        numbered.finish()
    }

    pub fn spawn_weapon(&mut self, weapon_id: u8, spawn_point: Vec3, spawn_as_present: bool) {
        let mut place = Writer::default();
        place.u8(weapon_id).i8(spawn_point.y as i32 as i8).i8(spawn_point.z as i32 as i8);
        let mut data = self.with_new_numbers(&place.finish());
        if !self.is_on_sockets {
            data.push(u8::from(spawn_as_present));
        }
        self.send_message_to_all_clients(&data, MsgType::WEAPON_SPAWNED, false, None, Way::default());
    }

    pub fn check_for_ground_weapons(&mut self) {
        if !self.is_server() || self.temp_pre_spawned_weapons.is_empty() {
            return;
        }
        let places: Vec<[f32; 2]> = self.temp_pre_spawned_weapons.iter().map(|(_, place)| *place).collect();
        let mut data = Writer::default();
        data.u16(places.len() as u16);
        for [y, z] in places {
            let weapon = self.get_next_weapon_spawn_id(false);
            let object = self.get_next_syncable_object_spawn_id(true);
            data.f32(y).f32(z).u16(weapon).u16(object);
        }
        self.send_message_to_all_clients(&data.finish(), MsgType::GROUND_WEAPONS_INIT, false, None, Way::default());
    }

    pub(super) fn ask_for_a_weapon(&mut self, weapon_spawn_id: u16, index: u8) {
        let mut data = Writer::default();
        data.u8(index).u16(weapon_spawn_id);
        self.send_to_server(&data.finish(), MsgType::CLIENT_REQUESTING_WEAPON_PICK_UP);
    }

    pub fn on_player_requesting_weapon_pick_up(&mut self, data: &[u8]) -> Result<(), Thrown> {
        let mut request = BinaryReader::new(data);
        request.u8()?;
        let weapon = self.spawned_weapons.get(request.u16()?);
        if weapon.is_some_and(Shared::is_there) {
            self.send_message_to_all_clients(data, MsgType::WEAPON_WAS_PICKED_UP, false, None, Way::default());
        }
        Ok(())
    }

    pub fn on_player_requesting_weapon_drop(&mut self, data: &[u8]) {
        let data = self.with_new_numbers(data);
        self.send_message_to_all_clients(&data, MsgType::WEAPON_DROPPED, false, None, Way::default());
    }

    pub fn on_player_dropped_weapon(&mut self, data: &[u8]) {
        self.on_player_requesting_weapon_drop(data);
    }

    pub fn on_player_throw_weapon(&mut self, data: &[u8], channel: u8) {
        let data = self.with_new_numbers(data);
        let way = Way::reliable_on(channel);
        self.send_message_to_all_clients(&data, MsgType::WEAPON_THROWN, false, None, way);
    }

    pub fn find_index_of_network_object(&self, name: &str) -> Option<usize> {
        self.network_spawnable_objects.iter().position(|object| object.name == name)
    }

    pub fn get_spawnable_network_object_by_index(&self, object_index: u16) -> Option<&NetworkSpawnable> {
        self.network_spawnable_objects.get(usize::from(object_index))
    }

    pub fn spawn_object(
        &mut self,
        name: &str,
        position: Vec3,
        euler_angles: Vec3,
        sync_position: bool,
    ) -> Result<(), String> {
        let index = self.find_index_of_network_object(name);
        let index = index.ok_or_else(|| format!("{name} is not in the list of what a network match can spawn"))?;
        let object = sync_position.then(|| self.get_next_syncable_object_spawn_id(false));
        let is_a_weapon = self.network_spawnable_objects[index].is_a_weapon;
        let weapon = is_a_weapon.then(|| self.get_next_weapon_spawn_id(false));
        let mut data = Writer::default();
        data.u16(index as u16).f32(position.y).f32(position.z);
        vector(&mut data, euler_angles);
        data.u8(SpawnableObjectType::of(is_a_weapon, sync_position).0);
        for number in object.into_iter().chain(weapon) {
            data.u16(number);
        }
        self.send_message_to_all_clients(&data.finish(), MsgType::OBJECT_SPAWNED, false, None, Way::default());
        Ok(())
    }

    fn spawn_request(seat: u8, place: Vec3) -> Writer {
        let mut data = Writer::default();
        data.u8(seat);
        vector(&mut data, place);
        vector(&mut data, WITHOUT_A_TURN);
        data
    }

    pub fn spawn_player(&mut self) {
        self.spawn_seat(self.local_player_index);
    }

    fn spawn_seat(&mut self, seat: u8) {
        const WAITS: u8 = 0;
        let mut data = Self::spawn_request(seat, Vec3::ZERO);
        data.u8(WAITS);
        self.send_message_to_all_clients(&data.finish(), MsgType::CLIENT_SPAWNED, false, None, Way::default());
    }

    pub fn spawn_all_players_on_this_machine(&mut self) {
        for seat in self.seats_here() {
            self.spawn_seat(seat);
        }
    }

    pub fn on_player_requesting_to_spawn(&mut self, data: &[u8], is_in_lobby: bool) {
        let mut answer = data.to_vec();
        let waits = !self.is_on_sockets && !is_in_lobby && self.get_players_in_lobby(true) > 1;
        answer.push(u8::from(waits));
        self.send_message_to_all_clients(&answer, MsgType::CLIENT_SPAWNED, false, None, Way::default());
    }

    pub fn request_spawn_player(&mut self, is_in_lobby: bool) -> Result<(), Thrown> {
        const JOINS_A_FIGHT_AT: Vec3 = Vec3 { x: 0.0, y: 12.0, z: 0.0 };
        if self.is_server() {
            self.spawn_player();
            return Ok(());
        }
        let place = if is_in_lobby { Vec3::ZERO } else { JOINS_A_FIGHT_AT };
        for seat in self.seats_here() {
            let data = Self::spawn_request(seat, place).finish();
            self.tell(self.server_id(), &data, MsgType::CLIENT_REQUESTING_TO_SPAWN, Way::default())?;
        }
        Ok(())
    }
}

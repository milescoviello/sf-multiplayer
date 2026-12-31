use sf_physics::math::{Vec3, vec3};
use sf_protocol::MsgType;

use super::clients::ping_all_users;
use super::elsewhere::{Elsewhere, Leap, WeaponFacts, WeaponToMake};
use super::numbers::Shared;
use super::spawning::SpawnableObjectType;
use crate::binary_reader::BinaryReader;
use crate::callback::Thrown;
use crate::network_player;
use crate::network_syncable_object;
use crate::p2p_package_handler::Way;

const SECONDS_BEFORE_A_FRESH_WEAPON_SYNCS: f32 = 0.3;

pub fn on_player_spawned(game: &mut impl Elsewhere, data: &[u8]) -> Result<(), Thrown> {
    const WAITS_AT: Vec3 = vec3(0.0, -100.0, 0.0);
    let mut data = BinaryReader::new(data);
    let (seat, place, turn) = (usize::from(data.u8()?), data.vector()?, data.vector()?);
    let waits = data.u8()? != 0;
    let place = if waits { WAITS_AT } else { place };
    let player = make_a_player(game, seat, place, turn)?;
    if place.is_the_same_as(Vec3::ZERO) {
        network_player::set_active(game, player, true);
    }
    let manager = game.manager();
    let client = manager.connected_clients.get(seat).ok_or(Thrown::IndexOutOfRange)?;
    let client = client.as_ref().ok_or(Thrown::NullReference)?;
    if client.controlled_locally(&manager.steam) {
        game.take_local_control(player);
        network_player::take_local_control(game, player);
    }
    enter_the_seat(game, seat, player);
    if waits {
        game.forced_die(player);
    } else {
        game.revive_player(player);
    }
    Ok(())
}

fn make_a_player(game: &mut impl Elsewhere, seat: usize, place: Vec3, turn: Vec3) -> Result<usize, Thrown> {
    let player = game.instantiate_player(place, turn).ok_or(Thrown::NullReference)?;
    game.seat_player(player, seat);
    game.network_player(player).init_network_spawn_id(seat as u16);
    Ok(player)
}

pub fn spawn_player_dummy(game: &mut impl Elsewhere, seat: usize) -> Result<usize, Thrown> {
    const WAITS_FOR_ITS_FIRST_PACKAGE_AT: Vec3 = vec3(0.0, -10.0, 0.0);
    let player = make_a_player(game, seat, WAITS_FOR_ITS_FIRST_PACKAGE_AT, Vec3::ZERO)?;
    enter_the_seat(game, seat, player);
    game.revive_player(player);
    Ok(player)
}

pub fn update_local_clients_data(game: &mut impl Elsewhere, seat: usize, player: usize) {
    let clients = &game.manager().connected_clients;
    if let Some(before) = clients.get(seat).and_then(Option::as_ref).and_then(|client| client.player_object) {
        game.forced_die(before);
    }
    if let Some(Some(client)) = game.manager().connected_clients.get_mut(seat) {
        client.player_object = Some(player);
    }
}

fn enter_the_seat(game: &mut impl Elsewhere, seat: usize, player: usize) {
    update_local_clients_data(game, seat, player);
    if let Some(place) = game.manager().players.get_mut(seat) {
        *place = Some(player);
    }
}

fn enter_the_list(game: &mut impl Elsewhere, weapon: Shared, weapon_spawn_id: u16) {
    game.init_network(weapon, weapon_spawn_id);
    let before = game.manager().spawned_weapons.set(weapon_spawn_id, weapon);
    if let Some(before) = before.filter(|before| before.is_there()) {
        game.destroy(before);
    }
}

fn sync(game: &mut impl Elsewhere, object: Shared, index: u16, sync_rotation: bool, dont_sync_for_seconds: f32) {
    game.syncable(object).init_network_index(index, sync_rotation, dont_sync_for_seconds);
    if let Some(before) = game.manager().add_syncable_object(index, object) {
        game.destroy(before);
    }
}

pub fn on_weapon_spawned(game: &mut impl Elsewhere, data: &[u8]) -> Result<(), Thrown> {
    const AS_PRESENT: u8 = 1;
    let mut data = BinaryReader::new(data);
    let (weapon, y, z) = (data.u8()?, data.i8()?, data.i8()?);
    let (weapon_spawn_id, index) = (data.u16()?, data.u16()?);
    let how = if game.manager().is_on_sockets { None } else { Some(data.u8()?) };
    let place = vec3(0.0, y.into(), z.into());
    let weapon = game.instantiate_weapon(WeaponToMake::OfTheSelection(weapon), place, None);
    let weapon = weapon.ok_or(Thrown::NullReference)?;
    enter_the_list(game, weapon, weapon_spawn_id);
    sync(game, weapon, index, false, 0.0);
    ping_all_users(game);
    if how == Some(AS_PRESENT) {
        game.change_to_present(weapon);
    }
    Ok(())
}

pub fn on_weapon_there(
    game: &mut impl Elsewhere,
    weapon: Shared,
    weapon_spawn_id: u16,
    index: u16,
    init_syncable_object: bool,
) {
    enter_the_list(game, weapon, weapon_spawn_id);
    if init_syncable_object {
        sync(game, weapon, index, false, SECONDS_BEFORE_A_FRESH_WEAPON_SYNCS);
    }
}

pub fn on_weapon_dropped(game: &mut impl Elsewhere, data: &[u8]) -> Result<(), Thrown> {
    const HUNDREDTHS: f32 = 100.0;
    const LEAP: Leap = Leap { velocity: vec3(0.0, 25.0, 0.0), spin: vec3(50.0, 0.0, 0.0), fastest_spin: 100.0 };
    let mut data = BinaryReader::new(data);
    let (weapon, y, z) = (data.u8()?, data.i16()?, data.i16()?);
    let (up, across) = (data.i8()?, data.i8()?);
    let (weapon_spawn_id, index) = (data.u16()?, data.u16()?);
    let place = vec3(0.0, f32::from(y) / HUNDREDTHS, f32::from(z) / HUNDREDTHS);
    let toward = vec3(0.0, f32::from(up) / HUNDREDTHS, f32::from(across) / HUNDREDTHS);
    let weapon = game.instantiate_weapon(WeaponToMake::WithNumber(i32::from(weapon) - 1), place, Some(toward));
    let weapon = weapon.ok_or(Thrown::NullReference)?;
    on_weapon_there(game, weapon, weapon_spawn_id, index, true);
    game.leap(weapon, LEAP);
    Ok(())
}

pub fn on_object_spawned(game: &mut impl Elsewhere, data: &[u8]) -> Result<(), Thrown> {
    let mut data = BinaryReader::new(data);
    let (object, y, z) = (data.u16()?, data.f32()?, data.f32()?);
    let (turn, kind) = (data.vector()?, SpawnableObjectType(data.u8()?));
    let is_a_weapon = kind.has_flag(SpawnableObjectType::WEAPON);
    let index = if kind.has_flag(SpawnableObjectType::SHALL_SYNC_POSITION) { Some(data.u16()?) } else { None };
    let weapon_spawn_id = if is_a_weapon { Some(data.u16()?) } else { None };
    let made = game.instantiate_network_object(object, vec3(0.0, y, z), turn).ok_or(Thrown::NullReference)?;
    if let Some(index) = index {
        sync(game, made, index, !is_a_weapon, 0.0);
    }
    if let Some(weapon_spawn_id) = weapon_spawn_id {
        enter_the_list(game, made, weapon_spawn_id);
    }
    Ok(())
}

pub fn on_ground_weapons_init(game: &mut impl Elsewhere, data: &[u8]) -> Result<(), Thrown> {
    let mut data = BinaryReader::new(data);
    for _ in 0..data.u16()? {
        let (y, z) = (data.f32()?, data.f32()?);
        let (weapon_spawn_id, index) = (data.u16()?, data.u16()?);
        let place = [y, z].map(f32::to_bits);
        let lies_there = |(_, at): &&(usize, [f32; 2])| at.map(f32::to_bits) == place;
        let weapon =
            game.manager().temp_pre_spawned_weapons.iter().find(lies_there).map(|(node, _)| Shared::Part(*node));
        if let Some(weapon) = weapon {
            if !game.manager().is_on_sockets {
                game.stop_syncing(weapon);
            }
            on_weapon_there(game, weapon, weapon_spawn_id, index, true);
        }
    }
    Ok(())
}

pub fn on_weapon_was_picked_up(game: &mut impl Elsewhere, data: &[u8]) -> Result<(), Thrown> {
    let mut data = BinaryReader::new(data);
    let (seat, weapon_spawn_id) = (data.u8()?, data.u16()?);
    let manager = game.manager();
    let Some(weapon) = manager.spawned_weapons.get(weapon_spawn_id) else { return Ok(()) };
    let client = manager.connected_clients.get(usize::from(seat)).ok_or(Thrown::IndexOutOfRange)?;
    let client = client.as_ref().ok_or(Thrown::NullReference)?;
    let player = client.player_object.ok_or(Thrown::NullReference)?;
    let is_here = client.controlled_locally(&manager.steam);
    if is_here && weapon == Shared::Destroyed {
        return Err(Thrown::NullReference);
    }
    let WeaponFacts { id, movement_ability, is_unending } = game.weapon_facts(weapon);
    if is_here {
        game.pick_up_weapon(player, id);
    }
    if let Some(ability) = movement_ability {
        game.set_movement_ability(player, ability);
    }
    count_a_picked_up_weapon(game, player);
    if weapon.is_there() && !is_unending {
        game.destroy(weapon);
    }
    Ok(())
}

fn count_a_picked_up_weapon(game: &mut impl Elsewhere, player: usize) {
    let mut stats = game.stats_of(player);
    stats.weapons_picked_up += 1;
    game.set_stats_of(player, stats);
}

pub fn request_weapon_pick_up(game: &mut impl Elsewhere, weapon_spawn_id: u16, index: u8) -> Result<(), Thrown> {
    let manager = game.manager();
    if !manager.is_server() {
        manager.ask_for_a_weapon(weapon_spawn_id, index);
        return Ok(());
    }
    let weapon = manager.spawned_weapons.get(weapon_spawn_id).filter(|weapon| *weapon != Shared::Default);
    let Some(weapon) = weapon else { return Ok(()) };
    let client = manager.connected_clients.get(usize::from(index)).ok_or(Thrown::IndexOutOfRange)?;
    let player = client.as_ref().and_then(|client| client.player_object).ok_or(Thrown::NullReference)?;
    if weapon == Shared::Destroyed {
        return Err(Thrown::NullReference);
    }
    let WeaponFacts { id, movement_ability, is_unending } = game.weapon_facts(weapon);
    game.pick_up_weapon(player, id);
    if let Some(ability) = movement_ability {
        game.set_movement_ability(player, ability);
    }
    if !is_unending {
        game.destroy(weapon);
    }
    count_a_picked_up_weapon(game, player);
    let [low, high] = weapon_spawn_id.to_le_bytes();
    let kind = MsgType::WEAPON_WAS_PICKED_UP;
    game.manager().send_message_to_all_clients(&[index, low, high], kind, true, None, Way::default());
    Ok(())
}

pub fn on_map_data_recieved(game: &mut impl Elsewhere, data: &[u8]) -> Result<(), Thrown> {
    let mut data = BinaryReader::new(data);
    let (y, z) = (data.f32()?, data.f32()?);
    if let Some(node) = game.manager().get_object_to_sync([y, z]) {
        game.set_map_data(node, data.rest());
    }
    Ok(())
}

pub fn on_map_info_recieved(game: &mut impl Elsewhere, info: &[u8]) {
    game.recieve_map_info(info);
}

pub fn init_synced_objects(game: &mut impl Elsewhere) {
    for object in game.synced_objects_without_weapons() {
        network_syncable_object::init(game, object);
    }
}

pub fn do_block_for_player(game: &mut impl Elsewhere, seat: usize) -> Result<(), Thrown> {
    let client = game.manager().connected_clients.get(seat).ok_or(Thrown::IndexOutOfRange)?;
    if let Some(player) = client.as_ref().ok_or(Thrown::NullReference)?.player_object {
        game.do_block(player);
    }
    Ok(())
}

pub fn clean_up_players(game: &mut impl Elsewhere) {
    let clients = game.manager().connected_clients.iter().flatten();
    let players: Vec<usize> = clients.filter_map(|client| client.player_object).collect();
    for player in players {
        game.destroy_player(player);
    }
}

pub fn update_ui(game: &mut impl Elsewhere) {
    game.update_the_ui();
}

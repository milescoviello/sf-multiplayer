use sf_physics::math::{Vec3, vec3};
use sf_protocol::MsgType;
use sf_protocol::wire::Reader;

use super::elsewhere::{Elsewhere, Leap, Syncing, WeaponFacts, WeaponToMake};
use super::numbers::Shared;
use super::spawning::{SHALL_SYNC_POSITION, WEAPON};
use crate::p2p_package_handler::Way;

const SECONDS_BEFORE_A_FRESH_WEAPON_SYNCS: f32 = 0.3;

fn read_vector(data: &mut Reader) -> Option<Vec3> {
    Some(vec3(data.f32()?, data.f32()?, data.f32()?))
}

pub fn on_player_spawned(game: &mut impl Elsewhere, data: &[u8]) {
    const WAITS_AT: Vec3 = vec3(0.0, -100.0, 0.0);
    let mut data = Reader::new(data);
    let (Some(seat), Some(place), Some(turn), Some(waits)) =
        (data.u8(), read_vector(&mut data), read_vector(&mut data), data.u8())
    else {
        return;
    };
    let (seat, waits) = (usize::from(seat), waits != 0);
    let place = if waits { WAITS_AT } else { place };
    let player = make_a_player(game, seat, place, turn);
    if place.is_the_same_as(Vec3::ZERO) {
        game.set_active(player);
    }
    let manager = game.manager();
    let Some(Some(client)) = manager.connected_clients.get(seat) else { return };
    if client.controlled_locally(&manager.steam) {
        game.take_local_control(player);
    }
    enter_the_seat(game, seat, player);
    if waits { game.forced_die(player) } else { game.revive_player(player) }
}

fn make_a_player(game: &mut impl Elsewhere, seat: usize, place: Vec3, turn: Vec3) -> usize {
    let player = game.instantiate_player(place, turn);
    game.color_player(player, seat);
    game.seat_player(player, seat);
    player
}

pub fn spawn_player_dummy(game: &mut impl Elsewhere, seat: usize) -> usize {
    const WAITS_FOR_ITS_FIRST_PACKAGE_AT: Vec3 = vec3(0.0, -10.0, 0.0);
    let player = make_a_player(game, seat, WAITS_FOR_ITS_FIRST_PACKAGE_AT, Vec3::ZERO);
    enter_the_seat(game, seat, player);
    game.revive_player(player);
    player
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
    if let Some(before) = before.filter(|before| *before != Shared::Default) {
        game.destroy(before);
    }
}

fn sync(game: &mut impl Elsewhere, object: Shared, syncing: Syncing) {
    game.init_network_index(object, syncing);
    if let Some(before) = game.manager().add_syncable_object(syncing.index, object) {
        game.destroy(before);
    }
}

pub fn on_weapon_spawned(game: &mut impl Elsewhere, data: &[u8], roll: &mut impl FnMut() -> i32) {
    const AS_PRESENT: u8 = 1;
    let mut data = Reader::new(data);
    let (Some(weapon), Some(y), Some(z)) = (data.u8(), data.i8(), data.i8()) else { return };
    let (Some(weapon_spawn_id), Some(index), Some(how)) = (data.u16(), data.u16(), data.u8()) else { return };
    let place = vec3(0.0, y.into(), z.into());
    let weapon = game.instantiate_weapon(WeaponToMake::OfTheSelection(weapon), place, None);
    enter_the_list(game, weapon, weapon_spawn_id);
    let syncing = Syncing { index, sync_rotation: false, dont_sync_for_seconds: 0.0, glides_like_a_weapon: true };
    sync(game, weapon, syncing);
    game.manager().ping_all_users(roll);
    if how == AS_PRESENT {
        game.change_to_present(weapon);
    }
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
        let dont_sync_for_seconds = SECONDS_BEFORE_A_FRESH_WEAPON_SYNCS;
        sync(game, weapon, Syncing { index, sync_rotation: false, dont_sync_for_seconds, glides_like_a_weapon: true });
    }
}

pub fn on_weapon_dropped(game: &mut impl Elsewhere, data: &[u8]) {
    const HUNDREDTHS: f32 = 100.0;
    const LEAP: Leap = Leap { velocity: vec3(0.0, 25.0, 0.0), spin: vec3(50.0, 0.0, 0.0), fastest_spin: 100.0 };
    let mut data = Reader::new(data);
    let (Some(weapon), Some(y), Some(z)) = (data.u8(), data.i16(), data.i16()) else { return };
    let (Some(up), Some(across)) = (data.i8(), data.i8()) else { return };
    let (Some(weapon_spawn_id), Some(index)) = (data.u16(), data.u16()) else { return };
    let place = vec3(0.0, f32::from(y) / HUNDREDTHS, f32::from(z) / HUNDREDTHS);
    let toward = vec3(0.0, f32::from(up) / HUNDREDTHS, f32::from(across) / HUNDREDTHS);
    let weapon = game.instantiate_weapon(WeaponToMake::WithNumber(i32::from(weapon) - 1), place, Some(toward));
    on_weapon_there(game, weapon, weapon_spawn_id, index, true);
    game.leap(weapon, LEAP);
}

pub fn on_object_spawned(game: &mut impl Elsewhere, data: &[u8]) {
    let mut data = Reader::new(data);
    let (Some(object), Some(y), Some(z)) = (data.u16(), data.f32(), data.f32()) else { return };
    let (Some(turn), Some(kind)) = (read_vector(&mut data), data.u8()) else { return };
    let is_a_weapon = kind & WEAPON != 0;
    let index = if kind & SHALL_SYNC_POSITION != 0 { data.u16() } else { None };
    let weapon_spawn_id = if is_a_weapon { data.u16() } else { None };
    let made = game.instantiate_network_object(object, vec3(0.0, y, z), turn);
    if let Some(index) = index {
        let glides_like_a_weapon = is_a_weapon;
        sync(
            game,
            made,
            Syncing { index, sync_rotation: !is_a_weapon, dont_sync_for_seconds: 0.0, glides_like_a_weapon },
        );
    }
    if let Some(weapon_spawn_id) = weapon_spawn_id {
        enter_the_list(game, made, weapon_spawn_id);
    }
}

pub fn on_ground_weapons_init(game: &mut impl Elsewhere, data: &[u8]) {
    let mut data = Reader::new(data);
    let Some(count) = data.u16() else { return };
    for _ in 0..count {
        let (Some(y), Some(z)) = (data.f32(), data.f32()) else { return };
        let (Some(weapon_spawn_id), Some(index)) = (data.u16(), data.u16()) else { return };
        let place = [y, z].map(f32::to_bits);
        let lies_there = |(_, at): &&(usize, [f32; 2])| at.map(f32::to_bits) == place;
        let weapon =
            game.manager().temp_pre_spawned_weapons.iter().find(lies_there).map(|(node, _)| Shared::Part(*node));
        if let Some(weapon) = weapon {
            game.stop_syncing(weapon);
            on_weapon_there(game, weapon, weapon_spawn_id, index, true);
        }
    }
}

pub fn on_weapon_was_picked_up(game: &mut impl Elsewhere, data: &[u8]) {
    let mut data = Reader::new(data);
    let Some((seat, weapon_spawn_id)) = data.u8().zip(data.u16()) else { return };
    let manager = game.manager();
    let (Some(weapon), Some(Some(client))) =
        (manager.spawned_weapons.get(weapon_spawn_id), manager.connected_clients.get(usize::from(seat)))
    else {
        return;
    };
    let Some(player) = client.player_object else { return };
    let is_here = client.controlled_locally(&manager.steam);
    let WeaponFacts { id, movement_ability, is_unending } = game.weapon_facts(weapon);
    if is_here {
        game.pick_up_weapon(player, id);
    }
    if let Some(ability) = movement_ability {
        game.set_movement_ability(player, ability);
    }
    count_a_picked_up_weapon(game, player);
    if weapon != Shared::Default && !is_unending {
        game.destroy(weapon);
    }
}

fn count_a_picked_up_weapon(game: &mut impl Elsewhere, player: usize) {
    let mut stats = game.stats_of(player);
    stats.weapons_picked_up += 1;
    game.set_stats_of(player, stats);
}

pub fn request_weapon_pick_up(game: &mut impl Elsewhere, weapon_spawn_id: u16, index: u8) {
    let manager = game.manager();
    if !manager.is_server() {
        manager.ask_for_a_weapon(weapon_spawn_id, index);
        return;
    }
    let weapon = manager.spawned_weapons.get(weapon_spawn_id).filter(|weapon| *weapon != Shared::Default);
    let client = manager.connected_clients.get(usize::from(index)).and_then(Option::as_ref);
    let (Some(weapon), Some(player)) = (weapon, client.and_then(|client| client.player_object)) else { return };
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
}

pub fn on_map_data_recieved(game: &mut impl Elsewhere, data: &[u8]) {
    let mut data = Reader::new(data);
    let Some((y, z)) = data.f32().zip(data.f32()) else { return };
    if let Some(node) = game.manager().get_object_to_sync([y, z]) {
        game.set_map_data(node, data.rest());
    }
}

pub fn on_map_info_recieved(game: &mut impl Elsewhere, info: &[u8]) {
    game.recieve_map_info(info);
}

pub fn init_synced_objects(game: &mut impl Elsewhere) {
    for object in game.synced_objects_without_weapons() {
        game.init_synced_object(object);
    }
}

pub fn do_block_for_player(game: &mut impl Elsewhere, seat: usize) {
    let client = game.manager().connected_clients.get(seat).and_then(Option::as_ref);
    if let Some(player) = client.and_then(|client| client.player_object) {
        game.do_block(player);
    }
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

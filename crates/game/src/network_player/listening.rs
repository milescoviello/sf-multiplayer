use sf_characters::{DamageType, EAchievement, PushKind};
use sf_physics::math::{Vec3, vec3};
use sf_physics::script::direction;
use sf_protocol::MsgType;
use sf_protocol::p2p::{Message, read_message};

use super::body::ThrownByNetwork;
use super::packages::{ATTACKING, read_state};
use super::sending::middle_of_the_limbs;
use crate::binary_reader::BinaryReader;
use crate::callback::Thrown;
use crate::multiplayer_manager::arriving::do_block_for_player;
use crate::multiplayer_manager::elsewhere::Elsewhere;
use crate::rounded_vectors::{ByteVector2, ShortVector2};
use crate::utf8_encoding::get_string;

fn read_p2p_packet(game: &mut impl Elsewhere, channel: u8) -> Option<Vec<u8>> {
    game.manager().packet_handler.read_p2p_packet(channel).map(|(_, data)| data)
}

fn read(raw_data: &[u8]) -> Result<Message<'_>, Thrown> {
    read_message(raw_data).ok_or(Thrown::EndOfTheMessage)
}

fn in_time<'a>(game: &mut impl Elsewhere, raw_data: &'a [u8]) -> Result<Option<Message<'a>>, Thrown> {
    let last_time_stamp = game.manager().last_time_stamp;
    Ok(Some(read(raw_data)?).filter(|message| message.timestamp >= last_time_stamp))
}

pub fn listen_for_dead_packages(game: &mut impl Elsewhere, player: usize, channel: u8) -> Result<(), Thrown> {
    while let Some(raw_data) = read_p2p_packet(game, channel) {
        let message = read(&raw_data)?;
        match message.kind {
            MsgType::PLAYER_FALL_OUT => sync_client_fall_out(game, player, message.body)?,
            MsgType::PLAYER_TALKED => sync_client_chat(game, player, message.body),
            MsgType::PLAYER_WON_WITH_RICOCHET => sync_client_won_with_ricochet(game, message.body)?,
            _ => {}
        }
    }
    Ok(())
}

pub fn listen_for_chat_messages(game: &mut impl Elsewhere, player: usize, channel: u8) -> Result<(), Thrown> {
    while let Some(raw_data) = read_p2p_packet(game, channel) {
        let message = read(&raw_data)?;
        if message.kind == MsgType::PLAYER_TALKED {
            sync_client_chat(game, player, message.body);
        }
    }
    Ok(())
}

pub fn listen_for_position_packages(game: &mut impl Elsewhere, player: usize, channel: u8) -> Result<(), Thrown> {
    while let Some(raw_data) = read_p2p_packet(game, channel) {
        let own = game.network_player(player);
        if !own.is_active && own.has_recieved_first_package {
            continue;
        }
        let Some(message) = in_time(game, &raw_data)? else { continue };
        if message.kind == MsgType::PLAYER_UPDATE {
            sync_client_state(game, player, message.body)?;
        }
    }
    Ok(())
}

pub fn listen_for_event_packages(game: &mut impl Elsewhere, player: usize, channel: u8) -> Result<(), Thrown> {
    while let Some(raw_data) = read_p2p_packet(game, channel) {
        if !game.network_player(player).is_active {
            continue;
        }
        let Some(message) = in_time(game, &raw_data)? else { continue };
        match message.kind {
            MsgType::PLAYER_TOOK_DAMAGE => sync_client_health(game, player, message.body)?,
            MsgType::PLAYER_FORCE_ADDED => sync_client_force_added(game, player, message.body)?,
            MsgType::PLAYER_LAVA_FORCE_ADDED => sync_client_lava_force_added(game, player, message.body)?,
            MsgType::PLAYER_FORCE_ADDED_AND_BLOCK => sync_client_block_force_added(game, player, message.body)?,
            MsgType::PLAYER_WON_WITH_RICOCHET => sync_client_won_with_ricochet(game, message.body)?,
            MsgType::WEAPON_THROWN => sync_client_weapon_throw(game, player, message.body)?,
            MsgType::REQUESTING_WEAPON_THROW if game.manager().is_server() => {
                game.manager().on_player_throw_weapon(message.body, channel);
            }
            MsgType::PLAYER_FALL_OUT => sync_client_fall_out(game, player, message.body)?,
            MsgType::PLAYER_TALKED => sync_client_chat(game, player, message.body),
            _ => {}
        }
    }
    Ok(())
}

pub fn sync_client_chat(game: &mut impl Elsewhere, player: usize, data: &[u8]) {
    if !game.shows_chat() {
        return;
    }
    let text = get_string(data);
    let local = game.manager().local_chat_manager;
    let who = if game.network_player(player).has_local_control { local } else { Some(player) };
    if let Some(who) = who {
        game.talk(who, &text);
    }
}

fn sync_client_block_force_added(game: &mut impl Elsewhere, player: usize, data: &[u8]) -> Result<(), Thrown> {
    let mut data = BinaryReader::new(data);
    let (limb, force, mode, player_index) = (data.u8()?, data.vector()?, data.u8()?, data.u8()?);
    push(game, player, limb, force, mode)?;
    do_block_for_player(game, player_index.into())
}

fn push(game: &mut impl Elsewhere, player: usize, limb: u8, force: Vec3, mode: u8) -> Result<(), Thrown> {
    let limb = usize::from(limb);
    if limb >= game.places_of_the_limbs(player).len() {
        return Err(Thrown::IndexOutOfRange);
    }
    if let Some(mode) = PushKind::of_unity(mode) {
        game.add_force(player, limb, force, mode);
    }
    Ok(())
}

fn sync_client_lava_force_added(game: &mut impl Elsewhere, player: usize, data: &[u8]) -> Result<(), Thrown> {
    let mut data = BinaryReader::new(data);
    let (limb, force, mode) = (data.u8()?, ByteVector2 { x: data.i8()?, y: data.i8()? }, data.u8()?);
    push(game, player, limb, force.to_vector3(), mode)
}

fn sync_client_force_added(game: &mut impl Elsewhere, player: usize, data: &[u8]) -> Result<(), Thrown> {
    const UNITS: f32 = 100.0;
    let mut data = BinaryReader::new(data);
    let (limb, y, z, mode) = (data.u8()?, data.i8()?, data.i8()?, data.u8()?);
    push(game, player, limb, vec3(0.0, f32::from(y) * UNITS, f32::from(z) * UNITS), mode)
}

pub(super) fn sync_client_fall_out(game: &mut impl Elsewhere, player: usize, data: &[u8]) -> Result<(), Thrown> {
    let mut data = BinaryReader::new(data);
    let index = usize::from(data.u8()?);
    let rotation = [data.f32()?, data.f32()?, data.f32()?, data.f32()?];
    let place = data.vector()?;
    if let Some(controller) = *game.manager().players.get(index).ok_or(Thrown::ArgumentOutOfRange)? {
        game.on_fall_out(controller);
    }
    game.play_the_fall(player, rotation, place);
    let mut stats = game.stats_of(player);
    stats.falls += 1;
    game.set_stats_of(player, stats);
    Ok(())
}

fn sync_client_health(game: &mut impl Elsewhere, player: usize, data: &[u8]) -> Result<(), Thrown> {
    let mut data = BinaryReader::new(data);
    let (attacker, damage) = (data.u8()?, data.f32()?);
    let toward = if data.u8()? != 0 { Some(vec3(0.0, data.f32()?, data.f32()?)) } else { None };
    if let Some(toward) = toward {
        let place = game.place_of_the_hip(player) + direction(toward);
        game.bleed(player, place, toward);
    }
    if data.u8() == Ok(DamageType::Punch.to_byte()) {
        game.play_punch_sound(player);
    }
    let has_local_control = game.network_player(player).has_local_control;
    game.take_damage(player, damage, attacker, has_local_control);
    Ok(())
}

fn sync_client_won_with_ricochet(game: &mut impl Elsewhere, data: &[u8]) -> Result<(), Thrown> {
    let index = usize::from(BinaryReader::new(data).u8()?);
    let client = game.manager().connected_clients.get(index).ok_or(Thrown::ArgumentOutOfRange)?.as_ref();
    let winner = client.and_then(|client| client.player_object).ok_or(Thrown::NullReference)?;
    if game.has_control(winner) {
        game.unlock_achievement(EAchievement::Ricochet);
    }
    Ok(())
}

fn read_throw(data: &[u8]) -> Result<ThrownByNetwork, Thrown> {
    let mut data = BinaryReader::new(data);
    let (just_drop, weapon_index) = (data.u8()? != 0, data.u8()?);
    let position = ShortVector2 { x: data.i16()?, y: data.i16()? }.to_vector3();
    let rotation = ByteVector2 { x: data.i8()?, y: data.i8()? }.to_vector3();
    let (mut aim_vector, mut spawn_index) = (Vec3::ZERO, 0);
    if !just_drop {
        aim_vector = ByteVector2 { x: data.i8()?, y: data.i8()? }.to_vector3();
        spawn_index = data.u16()?;
    }
    let sync_index = data.u16()?;
    Ok(ThrownByNetwork { just_drop, weapon_index, position, rotation, aim_vector, spawn_index, sync_index })
}

fn sync_client_weapon_throw(game: &mut impl Elsewhere, player: usize, data: &[u8]) -> Result<(), Thrown> {
    let thrown = read_throw(data)?;
    if !game.network_player(player).has_local_control || !thrown.just_drop {
        game.network_throw_weapon(player, thrown);
    }
    Ok(())
}

fn sync_client_state(game: &mut impl Elsewhere, player: usize, data: &[u8]) -> Result<(), Thrown> {
    if !std::mem::replace(&mut game.network_player(player).has_recieved_first_package, true) {
        game.hold_the_limbs(player, false);
        game.network_player(player).is_active = true;
    }
    let (position, weapon) = read_state(data)?;
    let place = position.position.to_vector3();
    game.network_player(player).last_package_position = place;
    let difference = place - middle_of_the_limbs(game, player);
    let start_pos = game.place_of(player);
    let own = game.network_player(player);
    (own.is_lerping, own.start_pos, own.end_pos) = (true, start_pos, start_pos + difference);
    let (fight_state, weapon_type) = (weapon.fight_state, weapon.weapon_type);
    game.set_fight_state(player, fight_state);
    if fight_state == ATTACKING {
        game.fire_packages(player, &weapon.projectile_packages, weapon_type);
    }
    if (fight_state == ATTACKING && weapon_type != 0) || fight_state == 0 {
        game.network_pick_up_weapon(player, weapon_type);
    }
    let rotation = [position.rotation.x, position.rotation.y].map(|part| f32::from(part) / 100.0);
    game.set_new_look_rotation(player, rotation);
    game.set_new_movement_type(player, position.movement_type);
    game.set_new_left_stick_y_value(player, f32::from(position.y_value) / 100.0);
    Ok(())
}

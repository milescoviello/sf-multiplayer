use sf_characters::{DamageType, KILLING_BLOW, PushKind};
use sf_physics::math::Vec3;
use sf_protocol::MsgType;
use sf_protocol::wire::Writer;

use super::listening::{sync_client_chat, sync_client_fall_out};
use super::packages::{ATTACKING, NetworkPositionPackage, NetworkWeaponPackage, write_state};
use crate::callback::Thrown;
use crate::multiplayer_manager::elsewhere::Elsewhere;
use crate::p2p_package_handler::Way;
use crate::rounded_vectors::{ByteVector2, ShortVector2, hundredths_of};

pub fn tick_sync_pos(game: &mut impl Elsewhere, player: usize, unscaled_delta_time: f32) -> Result<(), Thrown> {
    const SEND_RATE_PER_SECOND: f32 = 50.0;
    let own = game.network_player(player);
    own.current_send_tick_count += unscaled_delta_time;
    if own.current_send_tick_count >= 1.0 / SEND_RATE_PER_SECOND {
        send_new_client_state_package(game, player)?;
        game.network_player(player).current_send_tick_count = 0.0;
    }
    Ok(())
}

pub fn tick_sync_death(game: &mut impl Elsewhere, player: usize, unscaled_delta_time: f32) -> Result<(), Thrown> {
    const SEND_DEATH_RATE: f32 = 2.0;
    const DAMAGE_OF_THE_DEAD: f32 = 10_000.0;
    let own = game.network_player(player);
    if !own.is_active {
        return Ok(());
    }
    own.current_send_death_tick_count += unscaled_delta_time;
    if own.current_send_death_tick_count >= SEND_DEATH_RATE {
        unit_was_damaged(game, player, DAMAGE_OF_THE_DEAD, true, DamageType::Other, None)?;
        game.network_player(player).current_send_death_tick_count = 0.0;
    }
    Ok(())
}

pub fn send_new_client_state_package(game: &mut impl Elsewhere, player: usize) -> Result<(), Thrown> {
    let position = create_network_position_package(game, player);
    let weapon = create_network_weapon_package(game, player);
    let data = write_state(&position, &weapon).map_err(|_| Thrown::PackageIsTooBig)?;
    let own = game.network_player(player);
    let (channel, seat) = (own.update_channel, own.network_spawn_id);
    game.manager().on_player_moved(&data, channel, Some(seat.into()));
    Ok(())
}

pub(super) fn middle_of_the_limbs(game: &impl Elsewhere, player: usize) -> Vec3 {
    let limbs = game.places_of_the_limbs(player);
    let count = limbs.len() as f32;
    limbs.into_iter().fold(Vec3::ZERO, |sum, limb| sum + limb).map(|part| part / count)
}

fn create_network_position_package(game: &mut impl Elsewhere, player: usize) -> NetworkPositionPackage {
    const SECONDS_AHEAD: f32 = 0.05;
    let place = middle_of_the_limbs(game, player) + game.velocity_of_the_hip(player) * SECONDS_AHEAD;
    NetworkPositionPackage {
        position: ShortVector2::of(place),
        rotation: ByteVector2::new(game.look_rotation(player)),
        movement_type: game.take_movement_state(player),
        y_value: hundredths_of(game.stick_y(player)),
    }
}

fn create_network_weapon_package(game: &mut impl Elsewhere, player: usize) -> NetworkWeaponPackage {
    let fight_state = game.take_fight_state(player);
    let projectile_packages = if fight_state == ATTACKING { game.get_projectile_packages(player) } else { Vec::new() };
    NetworkWeaponPackage { weapon_type: game.current_weapon_index(player), fight_state, projectile_packages }
}

pub fn fall_out(game: &mut impl Elsewhere, player: usize, rotation: [f32; 4], point: Vec3) -> Result<(), Thrown> {
    let mut data = Writer::default();
    data.u8(game.manager().local_player_index);
    for part in rotation.into_iter().chain(point.to_array()) {
        data.f32(part);
    }
    let data = data.finish();
    sync_client_fall_out(game, player, &data)?;
    let own = game.network_player(player);
    let (channel, seat) = (own.event_channel, own.network_spawn_id);
    game.manager().on_player_fall_out(&data, channel, Some(seat.into()));
    Ok(())
}

fn seat_of_the_damager(game: &mut impl Elsewhere, player: usize) -> Result<u8, Thrown> {
    let Some(damager) = game.damager_of(player) else { return Ok(game.manager().local_player_index) };
    for (seat, client) in game.manager().connected_clients.iter().enumerate() {
        let client = client.as_ref().ok_or(Thrown::NullReference)?;
        if client.player_object == Some(damager) {
            return Ok(seat as u8);
        }
    }
    Ok(game.manager().local_player_index)
}

pub fn unit_was_damaged(
    game: &mut impl Elsewhere,
    player: usize,
    damage: f32,
    killing_blow: bool,
    damage_type: DamageType,
    particle_direction: Option<Vec3>,
) -> Result<(), Thrown> {
    let attacker = seat_of_the_damager(game, player)?;
    let mut data = Writer::default();
    data.u8(attacker).f32(if killing_blow { KILLING_BLOW } else { damage });
    data.u8(u8::from(particle_direction.is_some()));
    if let Some(direction) = particle_direction {
        data.f32(direction.y).f32(direction.z);
    }
    data.u8(damage_type.to_byte());
    let mut data = data.finish();
    let room_for_a_byte_too_much = data.len() + 1;
    data.resize(room_for_a_byte_too_much, 0);
    let channel = game.network_player(player).event_channel;
    game.manager().on_player_took_damage(&data, channel, attacker.into());
    Ok(())
}

pub fn throw_weapon(
    game: &mut impl Elsewhere,
    player: usize,
    (just_drop, index): (bool, u8),
    [position, rotation, aim_vector]: [Vec3; 3],
) {
    let mut data = Writer::default();
    data.u8(just_drop.into());
    write_dropped(&mut data, index, position, rotation);
    if !just_drop {
        let aim = ByteVector2::of(aim_vector);
        data.i8(aim.x).i8(aim.y);
    }
    let data = data.finish();
    let channel = game.network_player(player).event_channel;
    let manager = game.manager();
    if manager.is_server() {
        manager.on_player_throw_weapon(&data, channel);
    } else {
        let (kind, way) = (MsgType::REQUESTING_WEAPON_THROW, Way::reliable_on(channel));
        manager.packet_handler.send_p2p_packet_to_server(&manager.steam, &data, kind, Some(way));
    }
}

fn write_dropped(data: &mut Writer, index: u8, position: Vec3, rotation: Vec3) {
    let (position, rotation) = (ShortVector2::of(position), ByteVector2::of(rotation));
    data.u8(index).i16(position.x).i16(position.y).i8(rotation.x).i8(rotation.y);
}

pub fn drop_weapon(game: &mut impl Elsewhere, index: u8, position: Vec3, rotation: Vec3) {
    let mut data = Writer::default();
    write_dropped(&mut data, index, position, rotation);
    let data = data.finish();
    let manager = game.manager();
    if manager.is_server() {
        manager.on_player_dropped_weapon(&data);
    } else {
        manager.send_to_server(&data, MsgType::CLIENT_REQUEST_WEAPON_DROP);
    }
}

pub fn won_with_ricochet(game: &mut impl Elsewhere, player: usize) {
    const NOBODY: u8 = u8::MAX;
    let channel = game.network_player(player).event_channel;
    let manager = game.manager();
    let index = manager.players.iter().position(|own| *own == Some(player)).map_or(NOBODY, |index| index as u8);
    manager.on_player_won_with_ricochet(&[index], channel);
}

pub fn send_added_force_and_play_block(
    game: &mut impl Elsewhere,
    player: usize,
    (index, player_index): (u8, u8),
    force: Vec3,
    mode: PushKind,
) {
    let mut data = Writer::default();
    data.u8(index).f32(force.x).f32(force.y).f32(force.z).u8(mode.to_unity()).u8(player_index);
    let channel = game.network_player(player).event_channel;
    game.manager().on_player_blocked_added_force(&data.finish(), channel);
}

fn small_push(index: u8, force: ByteVector2, mode: PushKind) -> [u8; 4] {
    [index, force.x.to_le_bytes()[0], force.y.to_le_bytes()[0], mode.to_unity()]
}

pub fn send_added_lava_force(game: &mut impl Elsewhere, player: usize, index: u8, force: Vec3, mode: PushKind) {
    let channel = game.network_player(player).event_channel;
    game.manager().on_player_added_lava_force(&small_push(index, ByteVector2::of(force), mode), channel);
}

pub fn send_added_force(game: &mut impl Elsewhere, player: usize, index: u8, force: Vec3, mode: PushKind) {
    let channel = game.network_player(player).event_channel;
    let data = small_push(index, ByteVector2::with_big_numbers([force.y, force.z]), mode);
    game.manager().on_player_added_force(&data, channel);
}

pub fn on_talked(game: &mut impl Elsewhere, player: usize, text: &str) {
    let own = game.network_player(player);
    let (channel, seat) = (own.event_channel, own.network_spawn_id);
    game.manager().on_player_talked(text.as_bytes(), channel, seat.into());
    sync_client_chat(game, player, text.as_bytes());
}

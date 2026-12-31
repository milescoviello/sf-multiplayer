use sf_characters::PushKind;
use sf_maps::Part;
use sf_physics::math::{Vec3, vec3};
use sf_physics::script::{angle_degrees, direction, distance, length, product};
use sf_protocol::p2p::{Message, read_message};
use sf_protocol::wire::Writer;
use sf_protocol::{MsgType, SteamId};

use crate::binary_reader::BinaryReader;
use crate::callback::Thrown;
use crate::destructible_piece::received_destruction;
use crate::multiplayer_manager::Shared;
use crate::multiplayer_manager::elsewhere::Elsewhere;
use crate::p2p_package_handler::Way;
use crate::rounded_vectors::{ByteVector2, ShortVector2};
use crate::syncable_object_manager::{EVENT_CHANNEL, UPDATE_CHANNEL};

pub mod things;

const NO_INDEX: u16 = u16::MAX;
const SYNC_DELAY: f32 = 0.2;

#[derive(Clone, Debug, PartialEq)]
pub struct NetworkSyncableObject {
    pub index: u16,
    pub send_rate_per_second: f32,
    pub allow_force_from_client: bool,
    pub hard_sync: bool,
    pub sync_rotation: bool,
    pub only_recieve_init_state: bool,
    pub uses_move_along_path_using_force: bool,
    pub should_disable_all_rigid_bodies_on_init: bool,
    pub stop_when_kinematic: bool,
    pub dont_sync_pos: bool,
    pub dont_sync_for_seconds: f32,
    pub is_listening: bool,
    pub is_snake: bool,
    pub is_destructible: bool,
    pub(crate) has_started: bool,
    pub is_lerping: bool,
    pub has_recieved_hello_package: bool,
    pub update_index: i32,
    pub current_send_tick_count: f32,
    pub end_pos: Vec3,
    pub target_angle: Vec3,
    pub time_between_packages: f32,
    pub position_speed: f32,
    pub angle_to_travel: f32,
    pub rotation_speed: f32,
    pub distance_to_travel: Vec3,
    time_of_last_package: f32,
    last_snake_send_time: f32,
}

impl Default for NetworkSyncableObject {
    fn default() -> Self {
        Self {
            index: 0,
            send_rate_per_second: 5.0,
            allow_force_from_client: true,
            hard_sync: false,
            sync_rotation: true,
            only_recieve_init_state: false,
            uses_move_along_path_using_force: true,
            should_disable_all_rigid_bodies_on_init: true,
            stop_when_kinematic: false,
            dont_sync_pos: false,
            dont_sync_for_seconds: 0.0,
            is_listening: false,
            is_snake: false,
            is_destructible: false,
            has_started: false,
            is_lerping: false,
            has_recieved_hello_package: false,
            update_index: 0,
            current_send_tick_count: 0.0,
            end_pos: Vec3::ZERO,
            target_angle: Vec3::ZERO,
            time_between_packages: 0.0,
            position_speed: 0.0,
            angle_to_travel: 0.0,
            rotation_speed: 0.0,
            distance_to_travel: Vec3::ZERO,
            time_of_last_package: 0.0,
            last_snake_send_time: 0.0,
        }
    }
}

impl NetworkSyncableObject {
    pub fn of(part: &Part) -> Option<Self> {
        Some(match part {
            Part::Synced(own) => Self {
                index: own.index,
                send_rate_per_second: own.send_rate,
                allow_force_from_client: own.allow_force_from_client,
                hard_sync: own.hard_sync,
                sync_rotation: own.sync_rotation,
                only_recieve_init_state: own.only_initial_state,
                uses_move_along_path_using_force: own.uses_move_along_path,
                should_disable_all_rigid_bodies_on_init: own.disables_bodies_on_init,
                stop_when_kinematic: own.stops_when_kinematic,
                ..Self::default()
            },
            Part::Destructible(piece) => Self {
                index: piece.index,
                allow_force_from_client: piece.allow_force_from_client,
                sync_rotation: false,
                uses_move_along_path_using_force: false,
                should_disable_all_rigid_bodies_on_init: false,
                dont_sync_pos: true,
                is_destructible: true,
                ..Self::default()
            },
            _ => return None,
        })
    }

    pub fn init_network_index(&mut self, sync_index: u16, sync_rotation: bool, dont_sync_for_seconds: f32) {
        (self.index, self.sync_rotation) = (sync_index, sync_rotation);
        (self.dont_sync_for_seconds, self.is_listening) = (dont_sync_for_seconds, true);
    }

    pub fn on_destroy(&mut self) {
        self.is_listening = false;
    }
}

pub fn awake(game: &mut impl Elsewhere, object: Shared) {
    if !game.manager().matchmaking_handler.is_network_match {
        return;
    }
    let update_index = game.manager().update_index_handler.next_update_index();
    let (is_snake, follows_a_path) = (game.has_a_snake(object), game.current_position_index(object).is_some());
    let own = game.syncable(object);
    (own.update_index, own.is_snake) = (update_index, is_snake);
    own.only_recieve_init_state |= follows_a_path;
}

pub fn init(game: &mut impl Elsewhere, object: Shared) {
    let own = game.syncable(object);
    let (index, is_snake) = (own.index, own.is_snake);
    if index != NO_INDEX {
        own.is_listening = true;
        let manager = game.manager();
        if !manager.is_on_sockets
            && let Some(before) = manager.add_syncable_object(index, object)
        {
            game.destroy(before);
        }
    }
    game.init_rigid_bodies(object);
    let has_control = game.manager().syncable_objects_have_control;
    if !has_control && game.syncable(object).should_disable_all_rigid_bodies_on_init {
        disable_all_rigid_bodies(game, object);
    }
    if !is_snake {
        game.syncable(object).end_pos = game.place_and_up_of(object)[0];
    }
}

fn disable_all_rigid_bodies(game: &mut impl Elsewhere, object: Shared) {
    let is_kinematic = game.current_position_index(object).is_none() && !game.syncable(object).hard_sync;
    for body in 0..game.count_of_bodies(object) {
        game.set_body_kinematic(object, body, is_kinematic);
    }
    game.syncable(object).is_listening = true;
}

pub fn update_host(game: &mut impl Elsewhere) {
    let is_server = game.manager().is_server();
    game.manager().syncable_objects_have_control = is_server;
}

pub fn start(game: &mut impl Elsewhere, object: Shared) {
    if !game.manager().matchmaking_handler.is_network_match {
        return;
    }
    update_host(game);
    let own = game.syncable(object);
    if !own.only_recieve_init_state || !own.uses_move_along_path_using_force {
        return;
    }
    let (index, has_recieved_hello_package) = (own.index, own.has_recieved_hello_package);
    if game.manager().syncable_objects_have_control {
        if let Some(hello) = create_hello_package(game, object) {
            game.manager().send_object_hello(&hello, EVENT_CHANNEL);
        }
    } else if !has_recieved_hello_package {
        game.manager().sync_object_hello(&index.to_le_bytes(), EVENT_CHANNEL);
    }
}

fn create_hello_package(game: &mut impl Elsewhere, object: Shared) -> Option<Vec<u8>> {
    let position_index = game.current_position_index(object)?;
    let mut hello = Writer::default();
    hello.u16(game.syncable(object).index).u8(position_index);
    Some(hello.finish())
}

pub fn listen_for_packages(game: &mut impl Elsewhere, object: Shared, channel: u8, time: f32) -> Result<(), Thrown> {
    while let Some((remote, raw_data)) = game.manager().packet_handler.read_p2p_packet(channel) {
        if game.syncable(object).dont_sync_for_seconds > 0.0 {
            break;
        }
        hear_a_package(game, object, &raw_data, remote, time)?;
    }
    Ok(())
}

pub fn listen_for_event_packages(
    game: &mut impl Elsewhere,
    object: Shared,
    channel: u8,
    time: f32,
) -> Result<(), Thrown> {
    while let Some((remote, raw_data)) = game.manager().packet_handler.read_p2p_packet(channel) {
        hear_a_package(game, object, &raw_data, remote, time)?;
    }
    Ok(())
}

fn hear_a_package(
    game: &mut impl Elsewhere,
    object: Shared,
    raw_data: &[u8],
    remote: SteamId,
    time: f32,
) -> Result<(), Thrown> {
    let message = read_message(raw_data).ok_or(Thrown::EndOfTheMessage)?;
    if message.timestamp < game.manager().last_time_stamp {
        return Ok(());
    }
    received_package(game, object, &message, remote, time)
}

pub fn validate_package(position: Vec3, body_position: Vec3, velocity: Vec3) -> bool {
    distance(position, body_position - velocity) >= 1.0
}

pub fn clamp_degrees(degrees: f32) -> f32 {
    const ALL_AROUND: f32 = 360.0;
    let degrees = degrees % ALL_AROUND;
    if degrees < 0.0 { degrees + ALL_AROUND } else { degrees }
}

pub fn update(game: &mut impl Elsewhere, object: Shared, delta_time: f32) {
    let manager = game.manager();
    let is_guest = manager.matchmaking_handler.is_network_match && !manager.syncable_objects_have_control;
    let own = game.syncable(object);
    if is_guest && own.is_listening && !own.only_recieve_init_state && own.is_lerping && !own.is_snake {
        lerp_local_dummy(game, object, delta_time);
    }
}

fn lerp_local_dummy(game: &mut impl Elsewhere, object: Shared, delta_time: f32) {
    const RADIANS_FOR_A_DEGREE: f32 = 0.01;
    let [place, up] = game.place_and_up_of(object);
    let own = game.syncable(object);
    let way = direction(own.distance_to_travel) * own.position_speed * delta_time;
    let radians = product([own.rotation_speed, RADIANS_FOR_A_DEGREE, delta_time]) as f32;
    let target_angle = own.target_angle;
    game.move_object(object, place + way);
    game.turn_object(object, up, target_angle, radians);
}

pub fn late_update(game: &mut impl Elsewhere, object: Shared, unscaled_delta_time: f32) {
    const SECONDS_BEFORE_ANYTHING_IS_SENT: f32 = 1.0;
    const LOWEST: f32 = -50.0;
    if !game.manager().matchmaking_handler.is_network_match || game.match_time() < SECONDS_BEFORE_ANYTHING_IS_SENT {
        return;
    }
    let has_control = game.manager().syncable_objects_have_control;
    let own = game.syncable(object);
    if own.dont_sync_for_seconds > -SYNC_DELAY {
        own.dont_sync_for_seconds -= unscaled_delta_time;
    }
    let is_snake = own.is_snake;
    if has_control && own.is_listening && !is_snake && !own.only_recieve_init_state {
        tick_sync_pos(game, object, unscaled_delta_time);
    }
    if !is_snake && game.place_and_up_of(object)[0].y < LOWEST && game.syncable(object).is_listening {
        send_new_object_state_package(game, object);
        game.syncable(object).is_listening = false;
    }
}

fn tick_sync_pos(game: &mut impl Elsewhere, object: Shared, unscaled_delta_time: f32) {
    let frame = game.manager().update_index_handler.frame_update_index;
    let own = game.syncable(object);
    own.current_send_tick_count += unscaled_delta_time;
    if own.current_send_tick_count >= 1.0 / own.send_rate_per_second && own.update_index == frame {
        send_new_object_state_package(game, object);
        game.syncable(object).current_send_tick_count = 0.0;
    }
}

pub fn send_new_object_state_package(game: &mut impl Elsewhere, object: Shared) {
    let own = game.syncable(object);
    let (index, stops) = (own.index, own.stop_when_kinematic);
    if own.dont_sync_pos || (stops && game.is_kinematic(object)) {
        return;
    }
    let [position, rotation] = game.place_and_up_of(object).map(ShortVector2::of);
    let mut data = Writer::default();
    data.u16(index).i16(position.x).i16(position.y).i16(rotation.x).i16(rotation.y);
    game.manager().on_object_moved(&data.finish(), UPDATE_CHANNEL);
}

pub fn received_package(
    game: &mut impl Elsewhere,
    object: Shared,
    message: &Message,
    remote: SteamId,
    time: f32,
) -> Result<(), Thrown> {
    match message.kind {
        MsgType::PLAYER_FORCE_ADDED => sync_object_force(game, object, message.body)?,
        MsgType::OBJECT_HELLO if game.manager().syncable_objects_have_control => {
            if let Some(hello) = create_hello_package(game, object) {
                let manager = game.manager();
                let way = Way::reliable_on(EVENT_CHANNEL);
                let kind = MsgType::OBJECT_HELLO;
                manager.packet_handler.send_p2p_packet_to_user(&manager.steam, remote, &hello, kind, way);
            }
        }
        MsgType::OBJECT_HELLO => sync_object_hello_package(game, object, message.body)?,
        MsgType::OBJECT_UPDATE => sync_object_state(game, object, message.body, time)?,
        MsgType::OBJECT_DESTRUCTION_COLLISION if game.syncable(object).is_destructible => {
            received_destruction(game, object, message.body)?;
        }
        _ => {}
    }
    Ok(())
}

fn sync_object_force(game: &mut impl Elsewhere, object: Shared, data: &[u8]) -> Result<(), Thrown> {
    let mut data = BinaryReader::new(data);
    data.u16()?;
    let (body, y, z, mode) = (usize::from(data.u8()?), data.i8()?, data.i8()?, data.u8()?);
    if body >= game.count_of_bodies(object) {
        return Err(Thrown::IndexOutOfRange);
    }
    if let Some(mode) = PushKind::of_unity(mode) {
        let force = vec3(0.0, f32::from(y) * 100.0, f32::from(z) * 100.0);
        game.add_force_to_body(object, body, force, mode);
    }
    Ok(())
}

fn sync_object_hello_package(game: &mut impl Elsewhere, object: Shared, data: &[u8]) -> Result<(), Thrown> {
    let own = game.syncable(object);
    if std::mem::replace(&mut own.has_recieved_hello_package, true) || game.current_position_index(object).is_none() {
        return Ok(());
    }
    let mut data = BinaryReader::new(data);
    data.u16()?;
    game.set_new_position_index(object, data.u8()?);
    Ok(())
}

fn sync_object_state(game: &mut impl Elsewhere, object: Shared, data: &[u8], time: f32) -> Result<(), Thrown> {
    if game.syncable(object).dont_sync_pos {
        return Ok(());
    }
    let is_snake = game.syncable(object).is_snake || game.has_a_snake(object);
    game.syncable(object).is_snake = is_snake;
    let mut data = BinaryReader::new(data);
    data.u16()?;
    if is_snake {
        let target = game.manager().players.get(usize::from(data.u8()?)).copied().flatten();
        game.network_force_new_target(object, target);
        return Ok(());
    }
    let end_pos = ShortVector2 { x: data.i16()?, y: data.i16()? }.to_vector3();
    let target_angle = ShortVector2 { x: data.i16()?, y: data.i16()? }.to_vector3();
    let [place, up] = game.place_and_up_of(object);
    let own = game.syncable(object);
    let seconds = time - std::mem::replace(&mut own.time_of_last_package, time);
    own.time_between_packages = seconds;
    (own.end_pos, own.target_angle) = (end_pos, target_angle);
    own.distance_to_travel = end_pos - place;
    own.position_speed = length(own.distance_to_travel) / seconds;
    own.angle_to_travel = angle_degrees(up, target_angle);
    own.rotation_speed = own.angle_to_travel / seconds;
    own.is_lerping = true;
    Ok(())
}

pub fn force_added(game: &mut impl Elsewhere, object: Shared, rig_index: u8, force: Vec3, mode: PushKind) {
    let own = game.syncable(object);
    if !own.allow_force_from_client {
        return;
    }
    let index = own.index;
    let rounded = ByteVector2::with_big_numbers([force.y, force.z]);
    let mut data = Writer::default();
    data.u16(index).u8(rig_index).i8(rounded.x).i8(rounded.y).u8(mode.to_unity());
    game.add_force_to_body(object, rig_index.into(), force, mode);
    game.syncable(object).dont_sync_for_seconds = SYNC_DELAY;
    game.manager().on_player_added_force(&data.finish(), EVENT_CHANNEL);
}

pub fn new_snake_target(game: &mut impl Elsewhere, object: Shared, target_player_index: u8, time: f32) {
    const SECONDS_BETWEEN_TARGETS: f32 = 0.5;
    let own = game.syncable(object);
    if time - own.last_snake_send_time < SECONDS_BETWEEN_TARGETS {
        return;
    }
    own.last_snake_send_time = time;
    let mut data = Writer::default();
    data.u16(own.index).u8(target_player_index);
    let manager = game.manager();
    manager.on_object_moved(&data.finish(), UPDATE_CHANNEL);
    let target = manager.players.get(usize::from(target_player_index)).copied().flatten();
    game.network_force_new_target(object, target);
}

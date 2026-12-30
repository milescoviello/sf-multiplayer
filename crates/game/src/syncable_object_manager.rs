use sf_protocol::SteamId;
use sf_protocol::p2p::{Message, read_message};

use crate::binary_reader::BinaryReader;
use crate::callback::Thrown;
use crate::multiplayer_manager::Shared;
use crate::multiplayer_manager::elsewhere::Elsewhere;
use crate::network_syncable_object;

pub const UPDATE_CHANNEL: u8 = 10;
pub const EVENT_CHANNEL: u8 = 11;

pub fn late_update(game: &mut impl Elsewhere, time: f32) -> Result<(), Thrown> {
    listen_for_packages(game, UPDATE_CHANNEL, time)?;
    listen_for_packages(game, EVENT_CHANNEL, time)
}

fn listen_for_packages(game: &mut impl Elsewhere, channel: u8, time: f32) -> Result<(), Thrown> {
    while let Some((remote, raw_data)) = game.manager().packet_handler.read_p2p_packet(channel) {
        let message = read_message(&raw_data).ok_or(Thrown::EndOfTheMessage)?;
        if message.timestamp >= game.manager().last_time_stamp {
            received_package(game, &message, remote, channel == UPDATE_CHANNEL, time)?;
        }
    }
    Ok(())
}

fn received_package(
    game: &mut impl Elsewhere,
    message: &Message,
    remote: SteamId,
    is_update_package: bool,
    time: f32,
) -> Result<(), Thrown> {
    let index = BinaryReader::new(message.body).u16()?;
    let object = game.manager().get_synced_object(index).filter(|object| *object != Shared::Default);
    let Some(object) = object.filter(|object| game.is_active_and_enabled(*object)) else { return Ok(()) };
    let own = game.syncable(object);
    let waits = is_update_package && own.dont_sync_for_seconds > 0.0;
    if !own.is_listening || waits {
        return Ok(());
    }
    network_syncable_object::received_package(game, object, message, remote, time)
}

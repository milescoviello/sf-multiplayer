use sf_physics::math::{Vec3, vec3};
use sf_protocol::MsgType;
use sf_protocol::wire::Writer;

use crate::binary_reader::BinaryReader;
use crate::callback::Thrown;
use crate::multiplayer_manager::Shared;
use crate::multiplayer_manager::elsewhere::Elsewhere;
use crate::p2p_package_handler::Way;
use crate::rounded_vectors::ShortVector2;
use crate::syncable_object_manager::EVENT_CHANNEL;

pub(crate) fn received_destruction(game: &mut impl Elsewhere, object: Shared, data: &[u8]) -> Result<(), Thrown> {
    if game.manager().is_server() {
        game.manager().on_destructible_destroyed(data, EVENT_CHANNEL);
    }
    let mut data = BinaryReader::new(data);
    data.i16()?;
    let force = vec3(0.0, f32::from(data.i16()?) / 100.0, f32::from(data.i16()?) / 100.0);
    game.network_force_destruction(object, force, data.f32()?);
    Ok(())
}

pub fn send_destruct_message(game: &mut impl Elsewhere, object: Shared, force: Vec3, multiplier: f32) {
    let (index, rounded) = (game.syncable(object).index, ShortVector2::of(force));
    let mut data = Writer::default();
    data.u16(index).i16(rounded.x).i16(rounded.y).f32(multiplier);
    let (data, manager) = (data.finish(), game.manager());
    if manager.is_server() {
        manager.on_destructible_destroyed(&data, EVENT_CHANNEL);
        game.network_force_destruction(object, force, multiplier);
    } else {
        let (kind, way) = (MsgType::OBJECT_DESTRUCTION_COLLISION, Way::reliable_on(EVENT_CHANNEL));
        manager.packet_handler.send_p2p_packet_to_server(&manager.steam, &data, kind, Some(way));
    }
}

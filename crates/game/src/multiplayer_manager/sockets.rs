use sf_protocol::wire::Writer;
use sf_protocol::{MsgType, SteamId};

use super::elsewhere::Elsewhere;
use super::{MOST_PLAYERS, MultiplayerManager};
use crate::binary_reader::BinaryReader;
use crate::callback::Thrown;
use crate::p2p_package_handler::Way;

pub(super) const PLAYER_NAME: &str = "Philip";

impl MultiplayerManager {
    pub fn change_map_over_sockets(&mut self, next_level: i32, index_of_winner: u8) {
        if !self.is_server() {
            return;
        }
        self.un_ready_all_players();
        let mut data = Writer::default();
        data.i32(next_level).u8(index_of_winner);
        self.send_message_to_all_clients(&data.finish(), MsgType::MAP_CHANGE, false, None, Way::default());
    }
}

pub(super) fn take_the_time_of_the_change(manager: &mut MultiplayerManager, data: &[u8]) -> Result<(), Thrown> {
    let mut data = BinaryReader::new(data);
    data.i32()?;
    data.u8()?;
    manager.last_time_stamp = manager.steam.server_real_time;
    Ok(())
}

pub fn on_disconnected_over_sockets(game: &mut impl Elsewhere) -> Result<(), Thrown> {
    const BYE: &str = "Bye";
    let manager = game.manager();
    manager.has_been_accepted_from_server = false;
    for client in manager.connected_clients.clone().into_iter().flatten() {
        if client.client_id == SteamId::UNASSIGNED {
            return Err(Thrown::NullReference);
        }
        game.manager().packet_handler.sockets.disconnect(client.client_id, BYE)?;
        if let Some(player) = client.player_object {
            game.destroy_player(player);
        }
    }
    let manager = game.manager();
    manager.connected_clients = vec![None; MOST_PLAYERS];
    let players = manager.players.clone();
    game.save_devices_for_next_game(&players);
    Ok(())
}

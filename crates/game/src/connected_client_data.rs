use sf_protocol::SteamId;

use crate::client_stats::ClientStats;
use crate::steam::Steam;

#[derive(Clone, Debug, Default)]
pub struct ConnectedClientData {
    pub client_id: SteamId,
    pub player_object: Option<usize>,
    pub ready: bool,
    pub stats: ClientStats,
    control_over_a_socket: Option<bool>,
    pub ping_in_ms: f32,
}

impl ConnectedClientData {
    pub fn new(client_id: SteamId) -> Self {
        Self { client_id, ..Self::default() }
    }

    pub fn set_control(&mut self, control: bool) {
        self.control_over_a_socket = Some(control);
    }

    pub fn controlled_locally(&self, steam: &Steam) -> bool {
        self.control_over_a_socket.unwrap_or(self.client_id == steam.own)
    }

    pub fn player_name<'a>(&self, steam: &'a Steam) -> &'a str {
        steam.persona_names.get(&self.client_id).map_or("", String::as_str)
    }

    pub fn spawned(&self) -> bool {
        self.player_object.is_some()
    }

    pub fn ping(&self, steam: &Steam, is_hidden: bool) -> String {
        if is_hidden || self.controlled_locally(steam) {
            return String::new();
        }
        format!(" : {} ms", self.ping_in_ms.round_ties_even() as i32)
    }

    pub fn update_ping(&mut self, new_ping: f32) {
        self.ping_in_ms = f32::midpoint(self.ping_in_ms, new_ping);
    }
}

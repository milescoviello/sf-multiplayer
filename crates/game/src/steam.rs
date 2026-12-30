use std::collections::BTreeMap;

use sf_protocol::SteamId;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LobbyType {
    #[default]
    Private,
    FriendsOnly,
    Public,
    Invisible,
}

#[derive(Clone, Debug, Default)]
pub struct Steam {
    pub own: SteamId,
    pub lobby_owner: SteamId,
    pub lobby_members: Vec<SteamId>,
    pub lobby_member_limit: usize,
    pub server_real_time: u32,
    pub persona_names: BTreeMap<SteamId, String>,
}

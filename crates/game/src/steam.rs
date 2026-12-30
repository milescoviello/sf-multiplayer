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

impl LobbyType {
    pub fn name(self) -> &'static str {
        match self {
            Self::Private => "k_ELobbyTypePrivate",
            Self::FriendsOnly => "k_ELobbyTypeFriendsOnly",
            Self::Public => "k_ELobbyTypePublic",
            Self::Invisible => "k_ELobbyTypeInvisible",
        }
    }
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

impl Steam {
    pub fn is_user_inside_my_lobby(&self, user: SteamId) -> bool {
        self.lobby_members.iter().take(self.lobby_member_limit).any(|member| *member == user)
    }
}

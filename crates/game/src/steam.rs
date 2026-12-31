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
    pub fn with_name(name: &str) -> Option<Self> {
        [Self::Private, Self::FriendsOnly, Self::Public, Self::Invisible].into_iter().find(|own| own.name() == name)
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Private => "k_ELobbyTypePrivate",
            Self::FriendsOnly => "k_ELobbyTypeFriendsOnly",
            Self::Public => "k_ELobbyTypePublic",
            Self::Invisible => "k_ELobbyTypeInvisible",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum LobbyDistanceFilter {
    #[default]
    Close,
    Default,
    Far,
    Worldwide,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SteamRequest {
    AddRequestLobbyListDistanceFilter(LobbyDistanceFilter),
    RequestLobbyList,
    CreateLobby { lobby_type: LobbyType, max_players: usize },
    JoinLobby(SteamId),
    LeaveLobby(SteamId),
    SetLobbyType { lobby: SteamId, lobby_type: LobbyType },
    SetLobbyJoinable { lobby: SteamId, is_joinable: bool },
    SetLobbyData { lobby: SteamId, key: &'static str, value: &'static str },
    AcceptP2PSessionWithUser(SteamId),
    CloseP2PSessionWithUser(SteamId),
    RequestUserInformation(SteamId),
}

#[derive(Clone, Debug, Default)]
pub struct Steam {
    pub is_initialized: bool,
    pub own: SteamId,
    pub lobby_owner: SteamId,
    pub lobby_members: Vec<SteamId>,
    pub lobby_member_limit: usize,
    pub server_real_time: u32,
    pub persona_names: BTreeMap<SteamId, String>,
    pub lobbies_found: Vec<SteamId>,
    pub lobby_data: BTreeMap<SteamId, BTreeMap<String, String>>,
}

impl Steam {
    pub fn get_friend_persona_name(&self, user: SteamId) -> &str {
        self.persona_names.get(&user).map_or("", String::as_str)
    }

    pub(crate) fn request_user_information(&self, user: SteamId, requests: &mut Vec<SteamRequest>) -> bool {
        requests.push(SteamRequest::RequestUserInformation(user));
        !self.persona_names.contains_key(&user)
    }

    pub fn get_lobby_data(&self, lobby: SteamId, key: &str) -> &str {
        self.lobby_data.get(&lobby).and_then(|data| data.get(key)).map_or("", String::as_str)
    }
}

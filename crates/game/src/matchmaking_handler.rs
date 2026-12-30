use sf_protocol::SteamId;

use crate::steam::Steam;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JoinChoice {
    Ignored,
    RequestLobbyList { distance_filter: u8 },
    JoinDefaultSocket,
    JoinLobby { lobby: SteamId },
    CreateLobby { max_players: u8, private_lobby: bool },
}

#[derive(Clone, Debug, Default)]
pub struct MatchmakingHandler {
    pub distance_filter: u8,
    pub banned_lobbies: Vec<SteamId>,
    pub running_on_sockets: bool,
    pub lobby: SteamId,
    pub has_tried_joining_online: bool,
}

impl MatchmakingHandler {
    pub const CLOSE: u8 = 0;
    pub const DEFAULT: u8 = 1;

    pub fn is_inside_lobby(&self) -> bool {
        self.lobby.is_valid() && self.lobby.is_lobby()
    }

    pub fn is_host(&self, steam: &Steam) -> bool {
        self.is_inside_lobby() && steam.lobby_owner == steam.own
    }

    pub fn on_lobby_created(&mut self, lobby: SteamId) {
        self.lobby = lobby;
    }

    pub fn client_init_lobby_and_owner(&mut self, lobby: SteamId) {
        self.lobby = lobby;
    }

    pub fn disconnect(&mut self, show_screen: bool) -> bool {
        if !self.is_inside_lobby() {
            return false;
        }
        self.lobby = SteamId::UNASSIGNED;
        show_screen
    }

    pub fn join_server(&mut self, lobby: SteamId) -> JoinChoice {
        self.disconnect(!self.is_inside_lobby());
        self.has_tried_joining_online = true;
        JoinChoice::JoinLobby { lobby }
    }

    pub fn join_random_server(&mut self) -> JoinChoice {
        if self.running_on_sockets {
            return JoinChoice::JoinDefaultSocket;
        }
        JoinChoice::RequestLobbyList { distance_filter: self.distance_filter }
    }

    pub fn on_random_server_join_failed(&mut self) -> JoinChoice {
        if self.distance_filter < Self::DEFAULT {
            self.distance_filter += 1;
            return self.join_random_server();
        }
        self.distance_filter = Self::CLOSE;
        JoinChoice::CreateLobby { max_players: 4, private_lobby: false }
    }

    pub fn on_random_server_joined(
        &mut self,
        io_failure: bool,
        current_version: &str,
        lobby_versions: &[(SteamId, &str)],
        random_index: usize,
    ) -> JoinChoice {
        if io_failure {
            return JoinChoice::Ignored;
        }
        if lobby_versions.is_empty() {
            return self.on_random_server_join_failed();
        }
        let candidates: Vec<SteamId> = lobby_versions
            .iter()
            .filter(|(lobby, version)| *version == current_version && !self.banned_lobbies.contains(lobby))
            .map(|(lobby, _)| *lobby)
            .collect();
        if candidates.is_empty() {
            return self.on_random_server_join_failed();
        }
        self.join_server(candidates[random_index])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn lobby(number: u64) -> SteamId {
        SteamId(0x0184_0000_0000_0000 + number)
    }

    #[test]
    fn random_join_filters_version_and_banned_and_preserves_order() {
        let mut matchmaking = MatchmakingHandler::default();
        let versions = [(lobby(11), "1.0"), (lobby(22), "2.0"), (lobby(33), "1.0"), (lobby(44), "1.0")];
        matchmaking.banned_lobbies = vec![lobby(33)];
        let choice = matchmaking.on_random_server_joined(false, "1.0", &versions, 1);
        assert_eq!(choice, JoinChoice::JoinLobby { lobby: lobby(44) });
        assert!(matchmaking.has_tried_joining_online);
        assert_eq!(matchmaking.lobby, SteamId::UNASSIGNED);
        matchmaking.on_lobby_created(lobby(44));
        assert!(matchmaking.is_inside_lobby());
    }

    #[test]
    fn random_join_retries_distance_then_creates_lobby() {
        let mut matchmaking = MatchmakingHandler::default();
        let first = matchmaking.on_random_server_joined(false, "1.0", &[], 0);
        assert_eq!(first, JoinChoice::RequestLobbyList { distance_filter: MatchmakingHandler::DEFAULT });
        assert_eq!(matchmaking.distance_filter, MatchmakingHandler::DEFAULT);
        let second = matchmaking.on_random_server_joined(false, "1.0", &[], 0);
        assert_eq!(second, JoinChoice::CreateLobby { max_players: 4, private_lobby: false });
        assert_eq!(matchmaking.distance_filter, MatchmakingHandler::CLOSE);
    }

    #[test]
    fn random_join_ignores_io_failure_and_disconnects() {
        let mut matchmaking = MatchmakingHandler::default();
        matchmaking.client_init_lobby_and_owner(lobby(55));
        assert_eq!(matchmaking.on_random_server_joined(true, "1.0", &[], 0), JoinChoice::Ignored);
        assert_eq!(matchmaking.lobby, lobby(55));
        assert_eq!(matchmaking.join_server(lobby(66)), JoinChoice::JoinLobby { lobby: lobby(66) });
        assert_eq!(matchmaking.lobby, SteamId::UNASSIGNED);
        assert!(matchmaking.has_tried_joining_online);
        matchmaking.client_init_lobby_and_owner(lobby(77));
        assert!(matchmaking.disconnect(true));
        assert_eq!(matchmaking.lobby, SteamId::UNASSIGNED);
        matchmaking.client_init_lobby_and_owner(lobby(88));
        assert!(!matchmaking.disconnect(false));
        assert_eq!(matchmaking.lobby, SteamId::UNASSIGNED);
    }

    #[test]
    fn socket_join_uses_default_server() {
        let mut matchmaking = MatchmakingHandler { running_on_sockets: true, ..MatchmakingHandler::default() };
        assert_eq!(matchmaking.join_random_server(), JoinChoice::JoinDefaultSocket);
        assert!(!matchmaking.has_tried_joining_online);
    }
}

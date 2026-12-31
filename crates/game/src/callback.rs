use sf_protocol::{MsgType, SteamId};

use crate::matchmaking_handler::{on_lobby_chat_update, on_lobby_join_request};
use crate::multiplayer_manager::elsewhere::Elsewhere;
use crate::p2p_package_handler::on_p2p_session_request;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Callback {
    LobbyInvite,
    LobbyDataUpdate,
    LobbyChatUpdate { user: SteamId, change: u32 },
    LobbyChatMsg,
    LobbyGameCreated,
    GameLobbyJoinRequested { lobby: SteamId },
    P2PSessionRequest { remote: SteamId },
    P2PSessionConnectFail { remote: SteamId },
    SocketStatus,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Thrown {
    NotImplemented,
    MessageIsNotSetUp(MsgType),
    EndOfTheMessage,
    PackageIsTooBig,
    NullReference,
    IndexOutOfRange,
    ArgumentOutOfRange,
    WrongArgument,
    MissingArgument,
    WrongFormat,
    Fail,
}

impl Callback {
    fn is_for_the_lobby(self) -> bool {
        !matches!(self, Self::P2PSessionRequest { .. } | Self::P2PSessionConnectFail { .. } | Self::SocketStatus)
    }

    pub fn run(self, game: &mut impl Elsewhere) -> Result<(), Thrown> {
        let manager = game.manager();
        let is_heard = if self.is_for_the_lobby() {
            manager.matchmaking_handler.hears_steam
        } else {
            manager.packet_handler.hears_steam
        };
        if !is_heard {
            return Ok(());
        }
        match self {
            Self::LobbyInvite | Self::LobbyChatMsg | Self::LobbyGameCreated | Self::SocketStatus => {
                return Err(Thrown::NotImplemented);
            }
            Self::LobbyChatUpdate { user, change } => on_lobby_chat_update(game, user, change),
            Self::GameLobbyJoinRequested { lobby } => on_lobby_join_request(game, lobby),
            Self::P2PSessionRequest { remote } => on_p2p_session_request(game, remote),
            Self::LobbyDataUpdate | Self::P2PSessionConnectFail { .. } => {}
        }
        Ok(())
    }
}

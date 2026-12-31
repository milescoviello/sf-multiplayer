use sf_game::callback::{Callback, Thrown};
use sf_game::matchmaking_handler::{
    change_lobby_type, create_steam_lobby, disconnect, join_random_server, join_server, join_specific_server,
    on_lobby_chat_update, on_lobby_join_request, on_random_server_join_failed, on_random_server_joined,
    set_lobby_joinable, set_new_lobby_type, try_reconnect,
};
use sf_game::p2p_package_handler::{
    check_for_packages_on_channel, check_for_packages_on_channel_in_main_menu, check_message_type,
    on_p2p_session_request, read_message_buffer, update,
};
use sf_game::{LobbyType, MatchmakingHandler, PacketTypeStatistics, SentInAMatch, SteamRequest, Way};
use sf_protocol::{MsgType, SteamId};

use crate::manager::Match;
use crate::{bytes, name, number, user, yes};

fn lobby_type(name: &str) -> LobbyType {
    LobbyType::with_name(&format!("k_ELobbyType{name}")).expect("a type of a lobby")
}

pub fn asked(request: &SteamRequest) -> String {
    match request {
        SteamRequest::AddRequestLobbyListDistanceFilter(filter) => format!("looks as far as {}", *filter as i32),
        SteamRequest::RequestLobbyList => "asks for the lobbies".into(),
        SteamRequest::CreateLobby { lobby_type, max_players } => {
            format!("creates a lobby {} for {max_players}", lobby_type.name())
        }
        SteamRequest::JoinLobby(lobby) => format!("joins {}", name(*lobby)),
        SteamRequest::LeaveLobby(lobby) => format!("leaves {}", name(*lobby)),
        SteamRequest::SetLobbyType { lobby_type, .. } => format!("changes the lobby to {}", lobby_type.name()),
        SteamRequest::SetLobbyJoinable { is_joinable, .. } => format!("SetLobbyJoinable {}", yes(*is_joinable)),
        SteamRequest::SetLobbyData { key, value, .. } => format!("SetLobbyData {key} {value}"),
        SteamRequest::AcceptP2PSessionWithUser(user) => format!("accepts {}", name(*user)),
        SteamRequest::CloseP2PSessionWithUser(user) => format!("closes {}", name(*user)),
        SteamRequest::RequestUserInformation(user) => format!("asks about {}", name(*user)),
    }
}

fn callback(words: &[&str]) -> Callback {
    match *words {
        ["LobbyInvite_t"] => Callback::LobbyInvite,
        ["LobbyDataUpdate_t"] => Callback::LobbyDataUpdate,
        ["LobbyChatMsg_t"] => Callback::LobbyChatMsg,
        ["LobbyGameCreated_t"] => Callback::LobbyGameCreated,
        ["SocketStatusCallback_t"] => Callback::SocketStatus,
        ["LobbyChatUpdate_t", update] => {
            let (who, change) = update.split_once(':').expect("a user and a change");
            Callback::LobbyChatUpdate { user: user(who), change: number(change) }
        }
        ["GameLobbyJoinRequested_t", request] => {
            Callback::GameLobbyJoinRequested { lobby: SteamId(number(request.split(':').next().expect("a lobby"))) }
        }
        ["P2PSessionRequest_t", remote] => Callback::P2PSessionRequest { remote: user(remote) },
        ["P2PSessionConnectFail_t", remote] => Callback::P2PSessionConnectFail { remote: user(remote) },
        _ => panic!("no callback {words:?}"),
    }
}

impl Match {
    pub fn know_the_lobby(&mut self, lobby: SteamId) {
        self.manager.steam.lobby_data.insert(lobby, self.lobby_data.clone());
    }

    pub fn throws(&mut self, result: Result<(), Thrown>) {
        let Err(thrown) = result else { return };
        self.tell_the_packets();
        self.told.push(match thrown {
            Thrown::NotImplemented => "throws NotImplementedException".into(),
            Thrown::MessageIsNotSetUp(_) | Thrown::Fail => "throws Exception".into(),
            Thrown::EndOfTheMessage => "throws EndOfStreamException".into(),
            Thrown::PackageIsTooBig => "throws NotSupportedException".into(),
            Thrown::NullReference => "throws NullReferenceException".into(),
            Thrown::IndexOutOfRange => "throws IndexOutOfRangeException".into(),
            Thrown::ArgumentOutOfRange => "throws ArgumentOutOfRangeException".into(),
            Thrown::WrongArgument => "throws ArgumentException".into(),
            Thrown::MissingArgument => "throws ArgumentNullException".into(),
            Thrown::WrongFormat => "throws FormatException".into(),
        });
    }

    pub fn prepare_steam(&mut self, words: &[&str]) -> bool {
        let manager = &mut self.manager;
        match *words {
            ["refuses"] => self.steam_refuses = true,
            ["set", "P2PStatistics.mbytesSentTotal", total] => {
                manager.packet_handler.statistics.bytes_sent_total = number(total);
            }
            ["steamless"] => manager.steam.is_initialized = false,
            ["roll", roll] => self.next_roll = number(roll),
            ["mail", channel, from, data] => {
                let letters = manager.packet_handler.inbox.entry(number(channel)).or_default();
                letters.push_back((user(from), bytes(data)));
            }
            ["found", ref lobbies @ ..] => {
                for own in lobbies {
                    let (lobby, version) = own.split_once(':').expect("a lobby and its version");
                    let lobby = SteamId(number(lobby));
                    manager.steam.lobbies_found.push(lobby);
                    manager.steam.lobby_data.insert(lobby, [("Version".into(), version.into())].into());
                }
            }
            ["box"] => self.is_there_a_box = true,
            ["log"] => self.logs = true,
            ["event", ref callback @ ..] => {
                let result = self::callback(callback).run(self);
                self.throws(result);
            }
            ["set", "manager.mHasBeenInitializedFromServer", "true"] => manager.has_been_initialized_from_server = true,
            ["set", "packets.mHasHandler", "false"] => manager.packet_handler.has_handler = false,
            ["set", "OptionsHolder.HP", hp] => self.options.hp = number(hp),
            [
                "set",
                "MatchmakingHandler._instance"
                | "P2PPackageHandler._instance"
                | "manager.m_PlayerPrefab"
                | "manager.m_Colors",
                "null",
            ] => {}
            ["set", "lobby.mCurrentDistanceFilter", _] => {
                manager.matchmaking_handler.current_distance_filter = sf_game::LobbyDistanceFilter::Far;
            }
            ["look", what] => {
                let own = &manager.matchmaking_handler;
                let counts = &manager.packet_handler.statistics;
                let value = match what {
                    "OptionsHolder.HP" => self.options.hp.to_string(),
                    "MatchmakingHandler.mLobbyType" => own.lobby_type.name().into(),
                    "lobby.mCurrentConnectionType" => format!("{:?}", own.current_connection_type),
                    "lobby.mCurrentDistanceFilter" => {
                        format!("k_ELobbyDistanceFilter{:?}", own.current_distance_filter)
                    }
                    "loading.isShowingLoadingScreen" => yes(self.shows_the_loading_screen).into(),
                    "packets.mHasHandler" => yes(manager.packet_handler.has_handler).into(),
                    "packets.mPauseTraffic" => yes(manager.packet_handler.pause_traffic).into(),
                    "P2PStatistics.mBytesSentLastInterval" => counts.bytes_sent_last_interval.to_string(),
                    "P2PStatistics.mbytesSentTotal" => counts.bytes_sent_total.to_string(),
                    "P2PStatistics.mbytesPeak" => counts.bytes_peak.to_string(),
                    "P2PStatistics.mTotalPackages" => counts.total_packages.to_string(),
                    "P2PStatistics.mTotalTime" => counts.total_time.to_string(),
                    _ => return false,
                };
                self.told.push(format!("{what} {value}"));
            }
            _ => return false,
        }
        true
    }

    pub fn speak_of_the_lobby(&mut self, words: &[&str]) -> bool {
        let Some((method, with)) = words.split_first() else { return false };
        let Some(method) = method.strip_prefix("lobby.") else { return false };
        let manager = &mut self.manager;
        let own = &mut manager.matchmaking_handler;
        match (method, with) {
            ("Awake", []) => own.awake(),
            ("OnEnable", []) => own.on_enable(&manager.steam),
            ("CreateSteamLobby", [most, is_private]) => create_steam_lobby(self, number(most), *is_private == "true"),
            ("OnRandomServerJoinFailed", []) => on_random_server_join_failed(self),
            ("JoinRandomServer", []) => join_random_server(self),
            ("OnRandomServerJoined", [count, io_failure]) => {
                manager.steam.lobbies_found.truncate(number(count));
                on_random_server_joined(self, *io_failure == "true");
            }
            ("JoinServer", [lobby, _]) => join_server(self, SteamId(number(lobby))),
            ("OnLobbyCreated", [lobby]) => own.on_lobby_created(SteamId(number(lobby))),
            ("OnLobbyEnter", [lobby, _]) | ("ClientInitLobbyAndOwner", [lobby]) => {
                own.client_init_lobby_and_owner(SteamId(number(lobby)));
            }
            ("OnLobbyChatUpdate", [update]) => {
                let (who, change) = update.split_once(':').expect("a user and a change");
                on_lobby_chat_update(self, user(who), number(change));
            }
            ("OnLobbyJoinRequest", [request]) => {
                on_lobby_join_request(self, SteamId(number(request.split(':').next().expect("a lobby"))));
            }
            ("JoinSpecificServer", [lobby]) => join_specific_server(self, SteamId(number(lobby))),
            ("SetLobbyJoinable", []) => set_lobby_joinable(self),
            ("SetNewLobbyType", [kind]) => set_new_lobby_type(self, lobby_type(kind)),
            ("SetNetworkMatch", [is_one]) => own.is_network_match = *is_one == "true",
            ("ChangeLobbyType", [kind]) => change_lobby_type(self, lobby_type(kind)),
            ("TryReconnect", []) => try_reconnect(self),
            ("Disconnect", [shows]) => {
                let is_shown = disconnect(self, *shows == "true");
                self.tell_the_packets();
                self.gives(yes(is_shown));
            }
            _ => return self.ask_the_lobby(method, with),
        }
        true
    }

    fn ask_the_lobby(&mut self, method: &str, with: &[&str]) -> bool {
        let manager = &self.manager;
        let own = &manager.matchmaking_handler;
        let answer = match (method, with) {
            ("get_IsInsideLobby", []) => yes(own.is_inside_lobby()).into(),
            ("get_IsHost", []) => yes(own.is_host(&manager.steam)).into(),
            ("get_LobbyOwner", []) => name(manager.steam.lobby_owner),
            ("get_CurrentLobby", []) => name(own.lobby),
            ("get_HasTriedJoiningOnline", []) => yes(own.has_tried_joining_online).into(),
            ("get_IsNetworkMatch", []) => yes(own.is_network_match).into(),
            ("get_LobbyType", []) => own.lobby_type.name().into(),
            ("get_RunningOnSockets", []) => yes(own.running_on_sockets).into(),
            ("GetValueFromLobby", [key]) => own.get_value_from_lobby(&manager.steam, key).into(),
            ("IsUserInsideMyLobby", [who]) => {
                yes(MatchmakingHandler::is_user_inside_my_lobby(&manager.steam, user(who))).into()
            }
            _ => return false,
        };
        self.gives(answer);
        true
    }

    pub fn handle_packets(&mut self, words: &[&str]) -> bool {
        let manager = &mut self.manager;
        let own = &mut manager.packet_handler;
        match *words {
            ["packets.Init"] => own.init(),
            ["packets.OnEnable"] => own.on_enable(&manager.steam),
            ["packets.PauseNetworkTraffic"] => own.pause_network_traffic(),
            ["packets.ResumeNetworkTraffic"] => own.resume_network_traffic(),
            ["packets.OnP2PSessionRequest", remote] => on_p2p_session_request(self, user(remote)),
            ["packets.Awake"]
            | ["packets.OnP2PSessionConnectFail" | "packets.OnPersoneStateChanged" | "PingHandler.Init", _] => {}
            ["PingHandler.AddPingMessage", who, data] => {
                own.ping_handler.add_ping_message(user(&who["USER".len()..]), &bytes(data), own.unscaled_time);
            }
            _ => return false,
        }
        true
    }

    pub fn read_packets(&mut self, words: &[&str]) -> bool {
        let result = match *words {
            ["packets.Update"] => update(self),
            ["packets.CheckForPackagesOnChannel", channel, ref checks @ ..] => {
                check_for_packages_on_channel(self, number(channel), *checks != ["false"])
            }
            ["packets.CheckForPackagesOnChannelInMainMenu"] => check_for_packages_on_channel_in_main_menu(self, 0),
            ["packets.ReadMessageBuffer", data, from] => read_message_buffer(self, &bytes(data), user(from)),
            ["packets.CheckMessageType", data, kind, from] => {
                check_message_type(self, &bytes(data), crate::kind(kind), user(from))
            }
            _ => return false,
        };
        self.throws(result);
        true
    }

    pub fn count_what_is_sent(&mut self, words: &[&str]) -> bool {
        let manager = &mut self.manager;
        let own = &mut manager.packet_handler;
        match *words {
            ["packets.SendP2PPacketToUser", to, data, kind] => {
                own.send_p2p_packet_to_user(&manager.steam, user(to), &bytes(data), crate::kind(kind), Way::default());
            }
            ["statistics.StartRecording"] => own.statistics.start_recording(),
            ["statistics.Update"] => {
                let kilobits = own.statistics.update(self.seconds);
                let logs = self.logs.then_some(kilobits).flatten();
                self.told.extend(logs.map(|kilobits| format!("logs kB sent last 1 Second/s  : {kilobits}")));
            }
            ["statistics.StopRecording"] => {
                let sent = own.statistics.stop_recording();
                self.told.extend(in_words(&sent).into_iter().filter(|_| self.logs));
            }
            _ => return false,
        }
        true
    }
}

fn seven_digits(own: f32) -> String {
    const LARGEST_WITHOUT_AN_EXPONENT: i32 = 6;
    let digits = format!("{own:.6e}");
    let (digits, exponent) = digits.split_once('e').expect("an exponent");
    let exponent: i32 = number(exponent);
    if exponent > LARGEST_WITHOUT_AN_EXPONENT {
        return format!("{}E+{exponent:02}", digits.trim_end_matches('0').trim_end_matches('.'));
    }
    let decimals = usize::try_from(LARGEST_WITHOUT_AN_EXPONENT - exponent).expect("some decimals");
    let own = format!("{own:.decimals$}");
    if own.contains('.') { own.trim_end_matches('0').trim_end_matches('.').into() } else { own }
}

fn in_words(sent: &SentInAMatch) -> Vec<String> {
    let SentInAMatch { kilobits, kilobits_at_the_peak, seconds, packages, kilobits_per_second, of_each_type } = sent;
    let head = format!(
        "logs MATCH FINISHED! Total kB data sent this match {kilobits}  With a peak of: {kilobits_at_the_peak}kb/s \
         Lasted: {seconds} Seconds AND {packages} Total packages was sent!   AVG kbps: {}",
        seven_digits(*kilobits_per_second)
    );
    let of_a_type = |(kind, own): &(MsgType, PacketTypeStatistics)| {
        let kilobits = (own.amount_of_data_sent * 8) as f32 / 1000.0;
        format!("logs {} Msg: {} Data: {kilobits} Kb", crate::title(*kind), own.number_of_packages)
    };
    std::iter::once(head).chain(of_each_type.iter().map(of_a_type)).collect()
}

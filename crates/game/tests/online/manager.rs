use std::collections::BTreeMap;
use std::net::SocketAddr;

use sf_characters::CharacterStats;
use sf_game::map_info_syncable_base::MapInfoSyncableBase;
use sf_game::multiplayer_manager::clients;
use sf_game::multiplayer_manager::elsewhere::{Elsewhere, WeaponFacts};
use sf_game::net_peer::NetIncomingMessage;
use sf_game::udp_sockets::UdpSockets;
use sf_game::{
    ConnectedClientData, KickResponse, LobbyType, MAX_SECONDS_UNTIL_AUTO_START, MapWrapper, MultiplayerManager,
    NetworkSocketClientConnection, NetworkSocketServer, NetworkSpawnable, OptionsHolder, Shared,
    SocketPlayerLoginInformation, Way,
};
use sf_physics::math::{Vec3, vec3};
use sf_protocol::SteamId;

use crate::players::Figure;
use crate::things::Piece;
use crate::{bytes, name, number, packet, user, yes};

pub const LOBBY: SteamId = SteamId(0x0184_0000_0000_0077);
const FIRST_ROLL: i32 = 1000;
pub const FIRST_MADE: usize = 10_000;

pub fn vector(text: &str) -> Vec3 {
    let all: Vec<f32> = text.split(',').map(number).collect();
    vec3(all[0], all[1], all[2])
}

fn pair(text: &str) -> [f32; 2] {
    let (y, z) = text.split_once(',').expect("two numbers");
    [number(y), number(z)]
}

pub fn thing(name: &str) -> Shared {
    if name == "default" { Shared::Default } else { Shared::Loose(usize::from(name.as_bytes()[0])) }
}

fn called(names: &[Option<String>], own: Shared) -> String {
    match own {
        Shared::Default => "default".into(),
        Shared::Loose(own) if own >= FIRST_MADE => names[own - FIRST_MADE].clone().unwrap_or_else(|| "null".into()),
        Shared::Loose(own) | Shared::Part(own) => letter(own),
        _ => panic!("{own:?} has no letter"),
    }
}

pub fn letter(own: usize) -> String {
    char::from(own as u8).into()
}

fn list<T>(all: impl Iterator<Item = (String, T)>, name: impl Fn(T) -> String) -> String {
    let all: Vec<String> = all.map(|(key, value)| format!("{key}={}", name(value))).collect();
    format!("[{}]", all.join(" "))
}

#[derive(Default)]
pub struct Match {
    pub manager: MultiplayerManager,
    pub in_fight: bool,
    pub last_map: MapWrapper,
    pub players_alive: usize,
    pub saved_devices: usize,
    pub players_here: usize,
    pub custom_maps: Vec<u64>,
    pub needs_to_download: bool,
    pub lobby_data: BTreeMap<String, String>,
    pub has_a_box: bool,
    pub has_joined: bool,
    pub has_a_tag: bool,
    pub is_loading: bool,
    pub last_map_needed_downloading: bool,
    pub maps_option: u8,
    pub names: Vec<Option<String>>,
    pub stats: BTreeMap<usize, CharacterStats>,
    pub known_weapons: BTreeMap<usize, (u16, u8)>,
    pub facts: BTreeMap<usize, WeaponFacts>,
    pub numbered: BTreeMap<usize, u16>,
    pub pieces: BTreeMap<Shared, Piece>,
    pub body_of_a_thing: [Vec3; 2],
    pub fight_seconds: f32,
    pub parts: Vec<String>,
    pub states: Vec<Vec<u8>>,
    pub platforms: Vec<MapInfoSyncableBase>,
    pub player_ids: BTreeMap<usize, usize>,
    pub doomed: Vec<usize>,
    pub next_roll: i32,
    pub shows_the_loading_screen: bool,
    pub is_there_a_box: bool,
    pub logs: bool,
    pub steam_refuses: bool,
    pub it: (Vec3, String),
    pub figures: BTreeMap<usize, Figure>,
    pub seconds: f32,
    pub now: f32,
    pub options: OptionsHolder,
    pub told: Vec<String>,
    pub arrived: Vec<NetIncomingMessage>,
    pub own_server: Option<NetworkSocketServer>,
    pub own_client: Option<NetworkSocketClientConnection>,
    pub login: Option<SocketPlayerLoginInformation>,
    pub udp: UdpSockets,
    pub datagram: Option<(SocketAddr, Vec<u8>)>,
}

impl Match {
    pub fn new() -> Self {
        let mut manager = MultiplayerManager::new();
        (manager.steam.own, manager.steam.lobby_owner, manager.steam.server_real_time) = (user("a"), user("a"), 7);
        manager.matchmaking_handler.lobby = LOBBY;
        manager.steam.is_initialized = true;
        manager.packet_handler.has_handler = true;
        manager.steam.lobby_member_limit = 4;
        let last_map = MapWrapper { map_type: 0, map_data: vec![0; 4] };
        let lobby_data =
            [("Version", "25"), ("LobbyType", "k_ELobbyTypePublic")].map(|(key, value)| (key.into(), value.into()));
        Self {
            manager,
            last_map,
            players_here: 1,
            lobby_data: lobby_data.into(),
            next_roll: FIRST_ROLL,
            ..Self::default()
        }
    }

    pub fn on_sockets() -> Self {
        let mut own = Self::new();
        own.manager.is_on_sockets = true;
        own.give_both_peers();
        own
    }

    pub fn play(mut self, steps: &str) -> String {
        self.know_the_lobby(LOBBY);
        for step in steps.split("; ") {
            let words: Vec<&str> = step.split(' ').collect();
            self.bring_what_arrived();
            let is_known = self.prepare(&words)
                || self.prepare_the_rest(&words)
                || self.join_or_leave(&words)
                || self.arrive(&words)
                || self.hear(&words)
                || self.pass_on(&words)
                || self.try_to_pass_on(&words)
                || self.spawn(&words)
                || self.speak_of_clients(&words)
                || self.prepare_steam(&words)
                || self.dress(&words)
                || self.look_at_a_player(&words)
                || self.prepare_a_thing(&words)
                || self.look_at_a_thing(&words)
                || self.play_a_thing(&words)
                || self.play_a_player(&words)
                || self.speak_of_the_lobby(&words)
                || self.handle_packets(&words)
                || self.read_packets(&words)
                || self.count_what_is_sent(&words)
                || self.meet(&words)
                || self.talk_in_datagrams(&words);
            assert!(is_known, "no step {step}");
            self.tell_the_packets();
        }
        self.told.join("; ")
    }

    pub fn tell_the_packets(&mut self) {
        let sent = std::mem::take(&mut self.manager.packet_handler.outbox);
        self.tell_what_the_peers_do();
        self.told.extend(sent.into_iter().map(packet));
    }

    pub fn gives(&mut self, own: impl std::fmt::Display) {
        self.told.push(format!("gives {own}"));
    }

    fn destroys<T>(&mut self, own: Option<T>, name: impl Fn(T) -> String) {
        self.told.extend(own.map(|own| format!("destroys {}", name(own))));
    }

    fn prepare(&mut self, words: &[&str]) -> bool {
        let manager = &mut self.manager;
        match *words {
            ["own", own] => manager.steam.own = user(own),
            ["owner", owner] => manager.steam.lobby_owner = user(owner),
            ["realtime", time] => manager.steam.server_real_time = number(time),
            ["lobby", lobby] => manager.matchmaking_handler.lobby = SteamId(number(lobby)),
            ["map", map] => {
                let (kind, data) = map.split_once(':').expect("a kind and a map");
                self.last_map = MapWrapper { map_type: number(kind), map_data: bytes(data) };
            }
            ["alive", count] => self.players_alive = number(count),
            ["saved", count] => self.saved_devices = number(count),
            ["fight"] => self.in_fight = true,
            ["player", seat] => manager.local_player_index = number(seat),
            ["at", time] => manager.packet_handler.unscaled_time = number(time),
            ["type", "Private"] => manager.matchmaking_handler.lobby_type = LobbyType::Private,
            ["type", "FriendsOnly"] => manager.matchmaking_handler.lobby_type = LobbyType::FriendsOnly,
            ["type", "Public"] => manager.matchmaking_handler.lobby_type = LobbyType::Public,
            ["weapon", index, own] => _ = manager.spawned_weapons.set(number(index), thing(own)),
            ["clients", ref clients @ ..] => {
                let is_on_sockets = manager.is_on_sockets;
                let client = |who: &&str| {
                    let mut own = if is_on_sockets {
                        ConnectedClientData::over_a_socket(user(who), "someone".into())
                    } else {
                        ConnectedClientData::new(user(who))
                    };
                    if who.ends_with('!') {
                        own.set_control(true);
                    }
                    own.ready = who.ends_with('+');
                    own
                };
                manager.connected_clients = clients.iter().map(|who| (*who != ".").then(|| client(who))).collect();
            }
            ["spawnables", ref names @ ..] => {
                let object =
                    |name: &&str| NetworkSpawnable { name: (*name).into(), is_a_weapon: name.starts_with("Gun") };
                manager.network_spawnable_objects = names.iter().map(object).collect();
            }
            ["see", what] => self.told.push(format!("{what} {}", self.look_at(what))),
            _ => return false,
        }
        true
    }

    pub fn called(&self, own: Shared) -> String {
        called(&self.names, own)
    }

    fn look_at(&self, what: &str) -> String {
        let called = |own: Shared| self.called(own);
        let manager = &self.manager;
        let key = |[y, z]: [u32; 2]| format!("{},{}", f32::from_bits(y), f32::from_bits(z));
        match what {
            "mConnectedClients" => self.clients(),
            "mSpawnedWeapons" => list(manager.spawned_weapons.iter().map(|(id, own)| (id.to_string(), own)), called),
            "mSpawnedSyncableObjects" => {
                list(manager.spawned_syncable_objects.iter().map(|(id, own)| (id.to_string(), own)), called)
            }
            "mDestructiblePieces" => list(manager.destructible_pieces.iter().map(|(at, own)| (key(at), own)), letter),
            "mDestructiblePiecesRuntime" => {
                list(manager.destructible_pieces_runtime.iter().map(|(id, own)| (id.to_string(), own)), letter)
            }
            "mTempPreSpawnedWeapons" => {
                let all = manager.temp_pre_spawned_weapons.iter().map(|(own, at)| (key(at.map(f32::to_bits)), *own));
                list(all, letter)
            }
            _ => panic!("no field {what}"),
        }
    }

    fn clients(&self) -> String {
        let client = |own: &Option<ConnectedClientData>| {
            let own = own.as_ref();
            own.map_or("null".into(), |own| name(own.client_id) + if own.ready { "+" } else { "" })
        };
        format!("[{}]", self.manager.connected_clients.iter().map(client).collect::<Vec<_>>().join(" "))
    }

    fn pass_on(&mut self, words: &[&str]) -> bool {
        let manager = &mut self.manager;
        match *words {
            ["SendMessageToAllClients", data, kind] => {
                manager.send_message_to_all_clients(&bytes(data), crate::kind(kind), false, None, Way::default());
            }
            ["SendMessageToAllClients", data, kind, ignores] => {
                manager.send_message_to_all_clients(
                    &bytes(data),
                    crate::kind(kind),
                    ignores == "true",
                    None,
                    Way::default(),
                );
            }
            ["SendMessageToAllClients", data, kind, ignores, left_out, method, channel] => {
                let way = Way { method: crate::method(method), channel: number(channel) };
                let left_out = Some(user(&left_out["USER".len()..]));
                manager.send_message_to_all_clients(&bytes(data), crate::kind(kind), ignores == "true", left_out, way);
            }
            ["OnPlayerAddedForce", data, channel] => manager.on_player_added_force(&bytes(data), number(channel)),
            ["OnPlayerAddedLavaForce", data, channel] => {
                manager.on_player_added_lava_force(&bytes(data), number(channel));
            }
            ["OnPlayerBlockedAddedForce", data, channel] => {
                manager.on_player_blocked_added_force(&bytes(data), number(channel));
            }
            ["OnPlayerWonWithRicochet", data, channel] => {
                manager.on_player_won_with_ricochet(&bytes(data), number(channel));
            }
            ["OnObjectMoved", data, channel] => manager.on_object_moved(&bytes(data), number(channel)),
            ["OnDestructibleDestroyed", data, channel] => {
                manager.on_destructible_destroyed(&bytes(data), number(channel));
            }
            ["SendObjectHello", data, channel] => manager.send_object_hello(&bytes(data), number(channel)),
            ["SyncObjectHello", data, channel] => manager.sync_object_hello(&bytes(data), number(channel)),
            ["OptionsChanged", data] => manager.options_changed(&bytes(data)),
            ["SendMapInfo", data] => manager.send_map_info(&bytes(data)),
            ["SyncMapData", part] => {
                let (at, state) = part.split_once(':').expect("a place and a state");
                manager.sync_map_data(pair(at), &bytes(state));
            }
            ["ChangeMap", map, winner] if manager.is_on_sockets => {
                manager.change_map_over_sockets(number(map), number(winner));
            }
            ["ChangeMap", map, winner] => {
                let (kind, data) = map.split_once(':').expect("a kind and a map");
                let map = MapWrapper { map_type: number(kind), map_data: bytes(data) };
                manager.change_map(&map, number(winner));
            }
            ["InvokeDestructionEvent", at] => manager.invoke_destruction_event(pair(at)),
            _ => return false,
        }
        true
    }

    pub fn try_to_pass_on(&mut self, words: &[&str]) -> bool {
        let manager = &mut self.manager;
        let result = match *words {
            ["OnPlayerMoved", data, channel] => manager.on_player_moved(&bytes(data), number(channel), None),
            ["OnPlayerMoved", data, channel, seat] => {
                manager.on_player_moved(&bytes(data), number(channel), Some(number(seat)))
            }
            ["OnPlayerTalked", data, channel, seat] => {
                manager.on_player_talked(&bytes(data), number(channel), number(seat))
            }
            ["OnPlayerFallOut", data, channel] => manager.on_player_fall_out(&bytes(data), number(channel), None),
            ["OnPlayerFallOut", data, channel, seat] => {
                manager.on_player_fall_out(&bytes(data), number(channel), Some(number(seat)))
            }
            ["OnPlayerTookDamage", data, channel, seat] => {
                manager.on_player_took_damage(&bytes(data), number(channel), number(seat))
            }
            ["RequestSpawnPlayer", is_in_lobby] => manager.request_spawn_player(is_in_lobby == "true"),
            ["KickPlayer", seat, "IdleTooLong"] => manager.kick_player(number(seat), KickResponse::IdleTooLong),
            ["KickPlayer", seat, _] => manager.kick_player(number(seat), KickResponse::DidNotRecievePackages),
            ["RequestPlayerIndex"] => manager.request_player_index(self.saved_devices, self.players_alive),
            _ => return false,
        };
        self.throws(result);
        true
    }

    fn spawn(&mut self, words: &[&str]) -> bool {
        let is_in_lobby = self.is_in_lobby();
        let manager = &mut self.manager;
        match *words {
            ["GetNextWeaponSpawnID", ref from_end @ ..] => {
                let id = manager.get_next_weapon_spawn_id(*from_end == ["true"]);
                self.gives(id);
            }
            ["GetNextSyncableObjectSpawnID", ref from_end @ ..] => {
                let id = manager.get_next_syncable_object_spawn_id(*from_end == ["true"]);
                self.gives(id);
            }
            ["GetNextRuntimeDestructiblePieceSpawnID"] => {
                let id = manager.get_next_runtime_destructible_piece_spawn_id().expect("a free number");
                self.gives(id);
            }
            ["GetSyncedObject", index] => {
                let own =
                    manager.get_synced_object(number(index)).map_or("null".into(), |own| called(&self.names, own));
                self.gives(own);
            }
            ["AddSyncableObject", index, own] => {
                let gone = manager.add_syncable_object(number(index), thing(own));
                let gone = gone.map(|gone| called(&self.names, gone));
                self.destroys(gone, |gone| gone);
            }
            ["AddDestructiblePiece", at, own] => {
                let own = usize::from(own.as_bytes()[0]);
                let gone = if at.contains(',') {
                    manager.add_destructible_piece(pair(at), own)
                } else {
                    manager.add_runtime_destructible_piece(number(at), own)
                };
                self.destroys(gone, letter);
            }
            ["AddPreSpawnedWeapon", at, own] => manager.add_pre_spawned_weapon(pair(at), thing(own)),
            ["OnPlayerKicked", ..] => {}
            ["ClearWeapons"] => manager.clear_weapons(),
            ["ClearSyncableObjects"] => manager.clear_syncable_objects(),
            ["ClearDestructiblePieces"] => manager.clear_destructible_pieces(),
            ["SpawnWeapon", id, at, ref as_present @ ..] => {
                manager.spawn_weapon(number(id), vector(at), *as_present == ["true"]);
            }
            ["CheckForGroundWeapons"] => manager.check_for_ground_weapons(),
            ["OnPlayerRequestingWeaponDrop", data] => manager.on_player_requesting_weapon_drop(&bytes(data)),
            ["OnPlayerDroppedWeapon", data] => manager.on_player_dropped_weapon(&bytes(data)),
            ["OnPlayerThrowWeapon", data, channel] => manager.on_player_throw_weapon(&bytes(data), number(channel)),
            ["FindIndexOfNetworkObject", name] => {
                let index = manager.find_index_of_network_object(name).expect("an object of the list");
                self.gives(index);
            }
            ["GetSpawnableNetworkObjectByIndex", index] => {
                let name = manager.get_spawnable_network_object_by_index(number(index)).map(|own| own.name.clone());
                self.gives(name.expect("an object of the list"));
            }
            ["SpawnObject", name, at, turn, synced] => {
                let turn = if turn.contains(',') { vector(turn) } else { vec3(number(turn), 0.0, 0.0) };
                manager.spawn_object(name, vector(at), turn, synced == "true").expect("an object of the list");
            }
            ["OnPlayerRequestingToSpawn", data] => {
                manager.on_player_requesting_to_spawn(&bytes(data), is_in_lobby);
            }
            ["SpawnPlayer"] => manager.spawn_player(),
            ["SpawnAllPlayersOnThisMachine"] => manager.spawn_all_players_on_this_machine(),
            _ => return false,
        }
        true
    }

    fn speak_of_clients(&mut self, words: &[&str]) -> bool {
        let manager = &mut self.manager;
        match *words {
            ["GetPlayersInLobby", ref excluded @ ..] => {
                let count = manager.get_players_in_lobby(*excluded == ["true"]);
                self.gives(count);
            }
            ["GetConnectedPlayers"] => {
                let count = manager.get_connected_players();
                self.gives(count);
            }
            ["get_IsServer"] => {
                let own = yes(manager.is_server());
                self.gives(own);
            }
            ["get_IsAllowedToChangeOptions"] => {
                let own = yes(manager.is_allowed_to_change_options());
                self.gives(own);
            }
            ["get_mServerID"] => {
                let own = name(manager.steam.lobby_owner);
                self.gives(own);
            }
            ["get_LocalPlayerIndex"] => {
                let own = manager.local_player_index;
                self.gives(own);
            }
            ["get_ConnectedClients"] => {
                let own = self.clients();
                self.gives(own);
            }
            ["UnReadyAllPlayers"] => manager.un_ready_all_players(),
            ["ReadyUp"] => manager.ready_up(),
            ["CheckReadyPlayers"] => manager.check_ready_players(),
            ["OnPlayerJoined", own] => manager.on_player_joined(user(own)),
            ["PingAllUsers"] => clients::ping_all_users(self),
            ["PingUser", own] => clients::ping_user(self, user(own)),
            ["FlushChannel", channel] => manager.flush_channel(number(channel)),
            ["UpdatePingForUser", own, ping] => manager.update_ping_for_user(user(&own["USER".len()..]), number(ping)),
            ["pings"] => {
                let pings = manager.connected_clients.iter().flatten().map(|own| own.ping_in_ms.to_string());
                self.told.push(format!("pings {}", pings.collect::<Vec<_>>().join(" ")));
            }
            ["get_k_MAX_SECONDS_UNTIL_AUTO_START"] => self.gives(MAX_SECONDS_UNTIL_AUTO_START),
            _ => return false,
        }
        true
    }
}

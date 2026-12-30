use sf_characters::CharacterStats;
use sf_game::multiplayer_manager::elsewhere::{AfterTheDownload, ConnectionErrorType, Elsewhere};
use sf_game::multiplayer_manager::{joining, leaving};
use sf_game::{LobbyType, MapWrapper, MultiplayerManager, Shared};
use sf_protocol::SteamId;

use crate::manager::{Match, called};
use crate::{bytes, hex, name, number, user, yes};

const PLAYER_PARTS: usize = 1000;

fn title(own: bool) -> &'static str {
    yes(own)
}

fn numbers(maps: &[u64]) -> String {
    maps.iter().map(u64::to_string).collect::<Vec<_>>().join(" ")
}

fn in_order(stats: &CharacterStats) -> [u32; 13] {
    let CharacterStats {
        wins,
        kills,
        deaths,
        suicides,
        falls,
        crown_steals,
        bullets_hit,
        bullets_missed,
        bullets_shot,
        blocks,
        punches_landed,
        weapons_picked_up,
        weapons_thrown,
    } = *stats;
    [
        wins,
        kills,
        deaths,
        suicides,
        falls,
        crown_steals,
        bullets_hit,
        bullets_missed,
        bullets_shot,
        blocks,
        punches_landed,
        weapons_picked_up,
        weapons_thrown,
    ]
}

fn counted_from(first: i32) -> CharacterStats {
    let [
        wins,
        kills,
        deaths,
        suicides,
        falls,
        crown_steals,
        bullets_hit,
        bullets_missed,
        bullets_shot,
        blocks,
        punches_landed,
        weapons_picked_up,
        weapons_thrown,
    ] = std::array::from_fn(|at| (first + at as i32) as u32);
    CharacterStats {
        wins,
        kills,
        deaths,
        suicides,
        falls,
        crown_steals,
        bullets_hit,
        bullets_missed,
        bullets_shot,
        blocks,
        punches_landed,
        weapons_picked_up,
        weapons_thrown,
    }
}

impl Match {
    fn tell(&mut self, what: impl Into<String>) {
        self.tell_the_packets();
        self.told.push(what.into());
    }

    fn body(&mut self, name: &str) -> usize {
        self.names.push(Some(name.into()));
        self.names.len() - 1
    }

    fn name_of(&self, player: usize) -> &str {
        self.names[player].as_deref().unwrap_or("null")
    }

    pub fn prepare_the_rest(&mut self, words: &[&str]) -> bool {
        match *words {
            ["members", ref members @ ..] => {
                self.manager.steam.lobby_members.extend(members.iter().map(|own| user(own)));
            }
            ["limit", limit] => self.manager.steam.lobby_member_limit = number(limit),
            ["here", count] => self.players_here = number(count),
            ["custom", ref maps @ ..] => self.custom_maps = maps.iter().map(|map| number(map)).collect(),
            ["downloads"] => self.needs_to_download = true,
            ["lobbydata", key, value] => _ = self.lobby_data.insert(key.into(), value.into()),
            ["box"] => self.has_a_box = true,
            ["bodies", ref names @ ..] => {
                for (seat, name) in names.iter().enumerate().filter(|(_, name)| **name != ".") {
                    let body = self.body(name);
                    self.manager.players[seat] = Some(body);
                    self.manager.connected_clients[seat].as_mut().expect("a client").player_object = Some(body);
                }
            }
            ["stats", seat, first] => {
                let client = self.manager.connected_clients[number::<usize>(seat)].as_ref();
                let player = client.and_then(|own| own.player_object).expect("a player");
                self.stats.insert(player, counted_from(number(first)));
            }
            ["known", id, sync_index, weapon_id] => {
                let weapon = PLAYER_PARTS + number::<usize>(id);
                self.manager.spawned_weapons.set(number(id), Shared::Loose(weapon));
                self.known_weapons.insert(weapon, (number(sync_index), number(weapon_id)));
            }
            ["wins"] => {
                let players: Vec<usize> =
                    self.manager.connected_clients.iter().flatten().filter_map(|own| own.player_object).collect();
                let all = players.into_iter().map(|player| {
                    let counts = in_order(&self.stats_of(player)).map(|count| (count as i32).to_string());
                    format!("{}={}", self.name_of(player), counts.join(","))
                });
                let all = all.collect::<Vec<_>>().join(" ");
                self.told.push(format!("wins {all}"));
            }
            ["look", "OptionsHolder.maps"] => self.told.push(format!("OptionsHolder.maps {}", self.maps_option)),
            ["look", "OnlineBox.mJoined"] => self.told.push(format!("OnlineBox.mJoined {}", title(self.has_joined))),
            ["get_LastTimeStamp"] => self.gives(self.manager.last_time_stamp),
            ["get_HasBeenInitializedFromServer"] => self.gives(title(self.manager.has_been_initialized_from_server)),
            _ => return false,
        }
        true
    }

    pub fn join_or_leave(&mut self, words: &[&str]) -> bool {
        match *words {
            ["frame", seconds] => joining::go_on(self, number(seconds)),
            ["RemoveClientFromList", own] => {
                let is_removed = leaving::remove_client_from_list(self, user(own));
                self.gives(title(is_removed));
            }
            ["OnPlayerLeft", own] => leaving::on_player_left(self, user(own)),
            ["CheckForDisconnectedPlayers"] => leaving::check_for_disconnected_players(self),
            ["SendCustomMapsCycleToClients"] => leaving::send_custom_maps_cycle_to_clients(self),
            ["OnNewWorkshopMapsRecieved", data] => leaving::on_new_workshop_maps_recieved(self, &bytes(data)),
            ["OnMapChanged", data] => leaving::on_map_changed(self, &bytes(data)),
            ["OnDisconnected"] => leaving::on_disconnected(self),
            ["OnKicked", _] => leaving::on_kicked(self),
            ["OnClientAcceptedByServer"] => joining::on_client_accepted_by_server(self),
            ["RequestClientInit"] => joining::request_client_init(self.manager()),
            ["OnSceneStarted"] => joining::on_scene_started(self),
            ["AddClientToList", client, ref how @ ..] => {
                let [sends, guest] = [how.first().is_none_or(|own| *own == "true"), how.get(1) == Some(&"true")];
                joining::add_client_to_list(self, user(client), sends, guest);
            }
            ["GetStatusData", ref prefix @ ..] => {
                let prefix = prefix.first().map(|own| bytes(own)).unwrap_or_default();
                let data = joining::get_status_data(self, &prefix);
                self.gives(hex(&data));
            }
            ["OnPlayerRequestingIndex", data] => joining::on_player_requesting_index(self, &bytes(data)),
            ["OnInitFromServer", data] => joining::on_init_from_server(self, &bytes(data)),
            ["OnServerJoined", lobby, io_failure] => {
                let version = self.lobby_data["Version"].clone();
                assert_eq!(self.lobby_data["LobbyType"], LobbyType::Public.name());
                let lobby = SteamId(number(lobby));
                leaving::on_server_joined(self, io_failure == "true", lobby, &version, LobbyType::Public);
            }
            ["OnServerCreated", created, io_failure] => {
                let (result, lobby) = created.split_once(':').expect("a result and a lobby");
                leaving::on_server_created(self, io_failure == "true", number(result), SteamId(number(lobby)));
            }
            ["OnSocketServerJoined"] => leaving::on_socket_server_joined(self),
            ["OnSocketServerCreated"] => leaving::on_socket_server_created(self),
            _ => return false,
        }
        true
    }
}

impl Elsewhere for Match {
    fn manager(&mut self) -> &mut MultiplayerManager {
        &mut self.manager
    }

    fn kill_player(&mut self, player: usize) {
        self.tell(format!("KillPlayer {}", self.name_of(player)));
    }

    fn kill_all_players(&mut self) -> usize {
        self.tell("KillAllPlayers");
        self.players_here
    }

    fn disable_all_players(&mut self) {
        self.tell("DisableAllPlayers");
    }

    fn save_devices_for_next_game(&mut self, players: &[Option<usize>]) {
        let names: Vec<&str> = players.iter().map(|own| own.map_or("null", |own| self.name_of(own))).collect();
        let names = names.join(" ");
        self.tell(format!("SaveDevicesForNextGame {names}"));
    }

    fn saved_devices(&self) -> usize {
        self.saved_devices
    }

    fn players_alive(&self) -> usize {
        self.players_alive
    }

    fn is_in_fight(&self) -> bool {
        self.in_fight
    }

    fn is_in_lobby(&self) -> bool {
        self.last_map == MapWrapper { map_type: 0, map_data: vec![0; 4] }
    }

    fn last_map_number(&self) -> MapWrapper {
        self.last_map.clone()
    }

    fn set_last_map_number(&mut self, map: MapWrapper) {
        self.last_map = map;
    }

    fn network_all_players_died_but_one(&mut self, map: MapWrapper, winner: u8) {
        self.tell(format!("NetworkAllPlayersDiedButOne {}:{} {winner}", map.map_type, hex(&map.map_data)));
    }

    fn start_match_without_a_flight(&mut self, map: MapWrapper) {
        self.tell(format!("StartMatch {}:{} False", map.map_type, hex(&map.map_data)));
    }

    fn spawn_player_dummy(&mut self, seat: usize) -> usize {
        self.tell(format!("SpawnPlayerDummy {seat}"));
        self.body(&format!("dummy{seat}"))
    }

    fn set_active(&mut self, player: usize) {
        self.tell(format!("SetActive {}", self.name_of(player)));
    }

    fn destroy_player(&mut self, player: usize) {
        self.tell(format!("destroys {}", self.name_of(player)));
        self.names[player] = None;
    }

    fn stats_of(&self, player: usize) -> CharacterStats {
        self.stats.get(&player).copied().unwrap_or_default()
    }

    fn set_stats_of(&mut self, player: usize, stats: CharacterStats) {
        self.stats.insert(player, stats);
    }

    fn spawn_weapon_with_overflow(&mut self, weapon_id: u8, weapon_spawn_id: u16, sync_index: u16) {
        self.tell(format!("OnWeaponSpawned weapon{weapon_id} {weapon_spawn_id} {sync_index}"));
    }

    fn find_weapon_id(&self, weapon: Shared) -> Option<u8> {
        let Shared::Loose(weapon) = weapon else { return None };
        self.known_weapons.get(&weapon).map(|(_, weapon_id)| *weapon_id)
    }

    fn sync_index_of(&self, weapon: Shared) -> u16 {
        let Shared::Loose(weapon) = weapon else { panic!("{weapon:?} is no weapon") };
        self.known_weapons[&weapon].0
    }

    fn update_host(&mut self, synced: Shared) {
        self.tell(format!("UpdateHost {}", called(synced)));
    }

    fn has_a_box(&self) -> bool {
        self.has_a_box
    }

    fn play_box_animation(&mut self) {
        self.tell("PlayBoxAnimation");
    }

    fn box_joined(&mut self) {
        self.has_joined = true;
    }

    fn init_the_ui(&mut self) {
        self.tell("Init");
    }

    fn let_the_text_stay(&mut self) {
        self.tell("TextStay");
    }

    fn refresh_win_texts(&mut self) {
        self.tell("RefreshWinTexts");
    }

    fn load_for_seconds(&mut self, seconds: f32) {
        self.tell(format!("LoadForSeconds {seconds}"));
    }

    fn stop_loading(&mut self) {
        self.tell("StopLoading");
    }

    fn load_then_fail(&mut self, error: ConnectionErrorType, extra: String) {
        self.tell(format!("LoadThenFail {error:?} {extra}"));
    }

    fn go_back(&mut self) {
        self.tell("GoBack");
    }

    fn set_lever_active(&mut self) {
        self.tell("SetLeverActive");
    }

    fn remove_all_local_maps_from_workshop_cycle(&mut self) {
        self.tell("RemoveAllLocalMapsFromWorkshopCycle");
    }

    fn all_custom_maps_active(&self) -> Vec<u64> {
        self.custom_maps.clone()
    }

    fn new_map_cycle_loaded(&mut self, maps: &[u64], _: AfterTheDownload) -> bool {
        self.tell(format!("NewMapCycleLoaded {}", numbers(maps)));
        self.needs_to_download
    }

    fn options_data(&self) -> [u8; 4] {
        [0; 4]
    }

    fn network_options_changed(&mut self, data: &[u8]) {
        self.tell(format!("NetworkOptionsChanged {}", hex(data)));
    }

    fn network_map_changed(&mut self, maps: u8) {
        self.maps_option = maps;
    }

    fn close_session(&mut self, user: SteamId) {
        self.tell(format!("closes {}", name(user)));
    }

    fn set_lobby_joinable(&mut self, is_joinable: bool) {
        self.tell(format!("SetLobbyJoinable {}", title(is_joinable)));
    }

    fn set_lobby_data(&mut self, key: &str, value: &str) {
        self.lobby_data.insert(key.into(), value.into());
        self.tell(format!("SetLobbyData {key} {value}"));
    }

    fn disconnect(&mut self) {
        self.tell("Disconnect True");
    }

    fn try_reconnect(&mut self) {
        self.tell("TryReconnect");
    }
}

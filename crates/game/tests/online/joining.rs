use sf_characters::CharacterStats;
use sf_game::multiplayer_manager::elsewhere::{
    AfterTheDownload, ConnectionErrorType, Elsewhere, Leap, Syncing, WeaponFacts, WeaponToMake,
};
use sf_game::multiplayer_manager::{arriving, joining, leaving};
use sf_game::{ConnectedClientData, LobbyType, MapWrapper, MultiplayerManager, Shared};
use sf_physics::math::Vec3;
use sf_protocol::SteamId;

use crate::manager::thing;
use crate::manager::{FIRST_MADE, Match};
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

fn rounded(own: f32) -> String {
    let own = format!("{own:.4}");
    let own = own.trim_end_matches('0').trim_end_matches('.');
    if own == "-0" { "0".into() } else { own.into() }
}

fn place(Vec3 { x, y, z }: Vec3) -> String {
    [x, y, z].map(rounded).join(",")
}

fn radians(degrees: Vec3) -> String {
    place(degrees * 1.0_f32.to_radians())
}

fn number_of(object: Shared) -> usize {
    match object {
        Shared::Loose(own) | Shared::Part(own) => own,
        Shared::Default => panic!("the default has no number"),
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

    fn make(&mut self, name: &str, position: Vec3, how: &str) -> Shared {
        self.tell(format!("makes {name} at {}{how}", place(position)));
        Shared::Loose(FIRST_MADE + self.body(name))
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
            ["AssignBox", _] => self.has_a_box = true,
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
            ["facts", id, weapon_id, ability, is_unending] => {
                let weapon = self.manager.spawned_weapons.get(number(id)).expect("a weapon");
                let movement_ability = Some(number(ability)).filter(|ability| *ability != -1);
                let facts = WeaponFacts { id: number(weapon_id), movement_ability, is_unending: is_unending == "true" };
                self.facts.insert(number_of(weapon), facts);
            }
            ["ground", at, name] => {
                let (y, z) = at.split_once(',').expect("two numbers");
                self.manager.add_pre_spawned_weapon([number(y), number(z)], thing(name));
            }
            ["part", part] => {
                let (at, _) = part.split_once(':').expect("a place and a state");
                let (y, z) = at.split_once(',').expect("two numbers");
                self.manager.add_map_data_object([number(y), number(z)], self.parts.len());
                self.parts.push(at.into());
            }
            ["synced", name, ref weapon @ ..] => self.synced.push((name.into(), !weapon.is_empty())),
            ["blocker", _] => {}
            ["numbers"] => {
                let weapons: Vec<Shared> = self.manager.spawned_weapons.iter().map(|(_, own)| own).collect();
                let all =
                    weapons.into_iter().map(|own| format!("{}{}", self.called(own), self.numbered[&number_of(own)]));
                let all = all.collect::<Vec<_>>().join(" ");
                self.told.push(format!("numbers {all}"));
            }
            ["seats"] => {
                let name = |own: Option<usize>| own.map_or(".", |own| self.name_of(own));
                let clients = self.manager.connected_clients.iter();
                let clients: Vec<&str> =
                    clients.map(|own| name(own.as_ref().and_then(|own| own.player_object))).collect();
                let id = |own: usize| format!("{}{}", self.name_of(own), self.player_ids.get(&own).unwrap_or(&0));
                let players: Vec<String> = self.manager.players.iter().map(|own| own.map_or(".".into(), id)).collect();
                let seats = format!("seats {} / {}", clients.join(" "), players.join(" "));
                self.told.push(seats);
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
            ["look", what @ "MatchmakingHandler.mIsNetworkMatch"] => {
                self.told.push(format!("{what} {}", title(self.manager.is_network_match)));
            }
            ["tag"] => self.has_a_tag = true,
            ["needs"] => self.last_map_needed_downloading = true,
            ["look", what @ "game.isLoading"] => self.told.push(format!("{what} {}", title(self.is_loading))),
            ["look", what @ "workshop.m_lastMapNeededDownloading"] => {
                self.told.push(format!("{what} {}", title(self.last_map_needed_downloading)));
            }
            ["look", "OnlineBox.mJoined"] => self.told.push(format!("OnlineBox.mJoined {}", title(self.has_joined))),
            ["get_LastTimeStamp"] => self.gives(self.manager.last_time_stamp),
            ["get_HasBeenInitializedFromServer"] => self.gives(title(self.manager.has_been_initialized_from_server)),
            _ => return false,
        }
        true
    }

    pub fn join_or_leave(&mut self, words: &[&str]) -> bool {
        match *words {
            ["frame", seconds] => {
                for player in std::mem::take(&mut self.doomed) {
                    self.names[player] = None;
                }
                joining::go_on(self, number(seconds));
            }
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

impl Match {
    pub fn arrive(&mut self, words: &[&str]) -> bool {
        match *words {
            ["OnPlayerSpawned", data] => arriving::on_player_spawned(self, &bytes(data)),
            ["SpawnPlayerDummy", seat] => {
                let player = arriving::spawn_player_dummy(self, number(seat));
                self.gives(self.name_of(player).to_owned());
            }
            ["UpdateLocalClientsData", seat, name] => {
                let player = self.body(name);
                arriving::update_local_clients_data(self, number(seat), player);
            }
            ["OnWeaponSpawned", data] => {
                let mut roll = self.dice();
                arriving::on_weapon_spawned(self, &bytes(data), &mut roll);
            }
            ["OnWeaponSpawned", name, id, index, ref how @ ..] => {
                let weapon = Shared::Loose(FIRST_MADE + self.body(name));
                arriving::on_weapon_there(self, weapon, number(id), number(index), how.is_empty());
            }
            ["OnWeaponDropped", data] => arriving::on_weapon_dropped(self, &bytes(data)),
            ["OnObjectSpawned", data] => arriving::on_object_spawned(self, &bytes(data)),
            ["OnGroundWeaponsInit", data] => arriving::on_ground_weapons_init(self, &bytes(data)),
            ["OnWeaponWasPickedUp", data] => arriving::on_weapon_was_picked_up(self, &bytes(data)),
            ["RequestWeaponPickUp", id, seat] => arriving::request_weapon_pick_up(self, number(id), number(seat)),
            ["OnMapDataRecieved", data] => arriving::on_map_data_recieved(self, &bytes(data)),
            ["OnMapInfoRecieved", data] => arriving::on_map_info_recieved(self, &bytes(data)),
            ["ClearMapDataObjects"] => self.manager.clear_map_data_objects(),
            ["InitSyncedObjects"] => arriving::init_synced_objects(self),
            ["DoBlockForPlayer", seat] => arriving::do_block_for_player(self, number(seat)),
            ["CleanUpPlayers"] => arriving::clean_up_players(self),
            ["UpdateUI"] => arriving::update_ui(self),
            ["get_SpawnedWeapons"] => {
                let all: Vec<String> =
                    self.manager.spawned_weapon_objects().into_iter().map(|own| self.called(own)).collect();
                self.gives(format!("[{}]", all.join(" ")));
            }
            ["Awake"] => self.manager.awake(),
            ["Start"] => joining::start(self),
            ["OnMatchStart", _] => joining::on_match_start(self),
            ["GetGUIInfo"] => self.gives(""),
            ["Update" | "OnGUI"] => {}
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
        let seat = self.manager.players.iter().position(|own| *own == Some(player)).expect("a seat");
        self.tell(format!("KillPlayer {} in seat {seat}", self.name_of(player)));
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

    fn begin_to_load_a_map(&mut self) {
        (self.is_loading, self.last_map_needed_downloading) = (true, false);
    }

    fn network_all_players_died_but_one(&mut self, map: MapWrapper, winner: u8) {
        self.tell(format!("NetworkAllPlayersDiedButOne {}:{} {winner}", map.map_type, hex(&map.map_data)));
    }

    fn start_count_down(&mut self) {
        self.tell("StartCountDown");
    }

    fn start_match_without_a_flight(&mut self, map: MapWrapper) {
        self.tell(format!("StartMatch {}:{} False", map.map_type, hex(&map.map_data)));
    }

    fn instantiate_player(&mut self, position: Vec3, euler_angles: Vec3) -> usize {
        self.tell(format!("makes player at {} turned {}", place(position), radians(euler_angles)));
        self.body("player")
    }

    fn color_player(&mut self, player: usize, seat: usize) {
        self.tell(format!("colors a line of {} c{seat}", self.name_of(player)));
        self.tell(format!("colors a sprite of {} c{seat}", self.name_of(player)));
    }

    fn seat_player(&mut self, player: usize, seat: usize) {
        self.player_ids.insert(player, seat);
        self.tell(format!("SetCollision {} True", self.name_of(player)));
    }

    fn take_local_control(&mut self, player: usize) {
        self.tell("GetNextSavedDeviceForNetwork");
        self.tell(format!("Controller.TakeLocalControl {}", self.name_of(player)));
        self.tell(format!("NetworkPlayer.TakeLocalControl {}", self.name_of(player)));
    }

    fn revive_player(&mut self, player: usize) {
        self.tell(format!("RevivePlayer {}", self.name_of(player)));
    }

    fn forced_die(&mut self, player: usize) {
        let clients = &self.manager.connected_clients;
        let has_it =
            |own: &Option<ConnectedClientData>| own.as_ref().is_some_and(|own| own.player_object == Some(player));
        let client = clients.iter().position(has_it).map_or(-1, |client| client as i32);
        self.tell(format!("ForcedDie {} of client {client}", self.name_of(player)));
    }

    fn do_block(&mut self, player: usize) {
        self.tell(format!("DoBlock {}", self.name_of(player)));
    }

    fn pick_up_weapon(&mut self, player: usize, weapon_id: i32) {
        self.tell(format!("PickUpWeapon {} {weapon_id}", self.name_of(player)));
    }

    fn set_movement_ability(&mut self, player: usize, ability: i32) {
        self.tell(format!("SetMovementAbility {} {ability}", self.name_of(player)));
    }

    fn set_active(&mut self, player: usize) {
        self.tell(format!("SetActive {}", self.name_of(player)));
    }

    fn destroy_player(&mut self, player: usize) {
        self.tell(format!("destroys {}", self.name_of(player)));
        self.doomed.push(player);
    }

    fn stats_of(&self, player: usize) -> CharacterStats {
        self.stats.get(&player).copied().unwrap_or_default()
    }

    fn set_stats_of(&mut self, player: usize, stats: CharacterStats) {
        self.stats.insert(player, stats);
    }

    fn instantiate_weapon(&mut self, weapon: WeaponToMake, position: Vec3, toward: Option<Vec3>) -> Shared {
        let name = match weapon {
            WeaponToMake::OfTheSelection(index) => format!("choice{index}"),
            WeaponToMake::WithNumber(number) => format!("number{number}"),
            WeaponToMake::WithOverflow(id) => format!("weapon{id}"),
        };
        let facing = toward.map(|toward| format!(" facing {}", place(toward))).unwrap_or_default();
        self.make(&name, position, &facing)
    }

    fn instantiate_network_object(&mut self, index: u16, position: Vec3, euler_angles: Vec3) -> Shared {
        let name = self.manager.network_spawnable_objects[usize::from(index)].name.clone();
        self.make(&name, position, &format!(" turned {}", radians(euler_angles)))
    }

    fn init_network(&mut self, weapon: Shared, weapon_spawn_id: u16) {
        self.numbered.insert(number_of(weapon), weapon_spawn_id);
    }

    fn init_network_index(&mut self, object: Shared, syncing: Syncing) {
        let Syncing { index, sync_rotation, dont_sync_for_seconds, glides_like_a_weapon } = syncing;
        assert_ne!(sync_rotation, glides_like_a_weapon);
        let turns = title(sync_rotation);
        self.tell(format!("InitNetworkIndex {} {index} {turns} {dont_sync_for_seconds}", self.called(object)));
    }

    fn stop_syncing(&mut self, weapon: Shared) {
        self.tell(format!("destroys {}.NetworkSyncableObject", self.called(weapon)));
    }

    fn leap(&mut self, weapon: Shared, Leap { velocity, spin, fastest_spin }: Leap) {
        let name = self.called(weapon);
        self.tell(format!("switches the force of {name} off"));
        self.tell(format!("lets {name} spin {fastest_spin}"));
        self.tell(format!("pushes {name} {} VelocityChange", place(velocity)));
        self.tell(format!("turns {name} {} VelocityChange", place(spin)));
    }

    fn change_to_present(&mut self, weapon: Shared) {
        self.tell(format!("ChangeToPresent {}", self.called(weapon)));
    }

    fn weapon_facts(&self, weapon: Shared) -> WeaponFacts {
        self.facts[&number_of(weapon)]
    }

    fn destroy(&mut self, object: Shared) {
        self.tell(format!("destroys {}", self.called(object)));
    }

    fn synced_objects_without_weapons(&self) -> Vec<Shared> {
        let others = self.synced.iter().enumerate().filter(|(_, (_, is_a_weapon))| !is_a_weapon);
        others.map(|(at, _)| Shared::Part(at)).collect()
    }

    fn init_synced_object(&mut self, object: Shared) {
        self.tell(format!("Init {}", self.synced[number_of(object)].0));
    }

    fn set_map_data(&mut self, node: usize, state: &[u8]) {
        self.tell(format!("SetData {} {}", self.parts[node], hex(state)));
    }

    fn recieve_map_info(&mut self, info: &[u8]) {
        if self.has_a_tag {
            self.tell(format!("RecieveMapInfo {}", hex(info)));
        }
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
        self.tell(format!("UpdateHost {}", self.called(synced)));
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

    fn update_the_ui(&mut self) {
        self.tell("OnUpdated");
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

    fn disconnect(&mut self, show_screen: bool) {
        self.tell(format!("Disconnect {}", title(show_screen)));
    }

    fn try_reconnect(&mut self) {
        self.tell("TryReconnect");
    }
}

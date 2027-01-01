use sf_characters::{CharacterStats, MAP, SetMovementAbility, Thing};
use sf_maps::{MapPack, Part, Source, WeaponTiers};
use sf_physics::math::{Quat, Transform, Vec3};
use sf_physics::unity::{from_euler_degrees, look_along};
use sf_stage::{Level, State};

use crate::chat_manager::{ChatClip, ChatManager};
use crate::controller_handler::Device;
use crate::game::{Game, Happening};
use crate::level_selection::LevelSelection;
use crate::map_wrapper::MapWrapper;
use crate::multiplayer_manager::elsewhere::{
    AfterTheDownload, ConnectionErrorType, Elsewhere, Leap, WeaponFacts, WeaponToMake,
};
use crate::multiplayer_manager::{MultiplayerManager, Shared};
use crate::network_player;
use crate::steam::SteamRequest;
use crate::travel::Routine;
use crate::workshop::{ItemState, Items};
use crate::workshop_maps_loader::LoaderRequest;

mod body;
mod chat;
mod events;
mod frame;
mod things;

#[derive(Clone, Debug, PartialEq)]
pub enum OnScreen {
    Bleeds { player: usize, place: Vec3, toward: Vec3 },
    Falls { player: usize, rotation: [f32; 4], place: Vec3 },
    Blocks { player: usize },
    PlaysInTheChat { player: usize, clip: ChatClip },
    BubbleBobs { player: usize },
    PlayersChange,
    WinTextsChange,
    TextStays,
    Loads,
    LoadingText(String),
    LoadsForSeconds(f32),
    StopsLoading,
    LoadsThenFails { error: ConnectionErrorType, extra: String },
    LoadsMaps { maps: Vec<u64>, then: AfterTheDownload },
    Restarts,
}

impl Game {
    pub(crate) fn show(&mut self, what: OnScreen) {
        self.happened.push(Happening::OnScreen(what));
    }

    pub(crate) fn load_screen_then_fail(&mut self, error: ConnectionErrorType, extra: String) {
        const SECONDS_UNTIL_IT_FAILS: f64 = 1.0;
        self.show(OnScreen::LoadsThenFails { error, extra });
        self.manager.routines.push(Routine::ShowTheErrorText { until: self.realtime + SECONDS_UNTIL_IT_FAILS });
    }

    fn show_what_the_loader_does(&mut self, request: LoaderRequest) {
        match request {
            LoaderRequest::StartLoading => self.show(OnScreen::Loads),
            LoaderRequest::ChangeLoadingScreenText(text) => self.show(OnScreen::LoadingText(text)),
            LoaderRequest::StopLoading => self.show(OnScreen::StopsLoading),
            LoaderRequest::LoadThenFail(error) => self.load_screen_then_fail(error, String::new()),
            LoaderRequest::CallBack(_) => {}
        }
    }

    fn weapon_to_make(&self, weapon: WeaponToMake) -> Option<usize> {
        let tiers = &self.files.pack.weapon_tiers;
        match weapon {
            WeaponToMake::OfTheSelection(index) => {
                self.weapon_selection_handler.get_weapon_by_index(usize::from(index))
            }
            WeaponToMake::WithNumber(number) => WeaponTiers::weapon_with(tiers.find_weapon_by_index(number)?),
            WeaponToMake::WithOverflow(id) => WeaponTiers::weapon_with(tiers.get_weapon_with_index_and_over_flow(id)?),
        }
    }
}

struct InThePack<'a> {
    pack: &'a MapPack,
    wanted: Vec<u64>,
}

impl Items for InThePack<'_> {
    fn item_state(&self, item: u64) -> ItemState {
        let is_here = self.pack.maps.iter().any(|own| own.source == Some(Source::Workshop(item)));
        if is_here { ItemState::INSTALLED } else { ItemState::NONE }
    }

    fn download_item(&mut self, item: u64, _: bool) -> bool {
        self.wanted.push(item);
        true
    }
}

impl Elsewhere for Game {
    fn manager(&mut self) -> &mut MultiplayerManager {
        &mut self.multiplayer_manager
    }

    fn kill_player(&mut self, player: usize) {
        Self::kill_player(self, player);
    }

    fn kill_all_players(&mut self) -> usize {
        Self::kill_all_players(self)
    }

    fn disable_all_players(&mut self) {
        Self::disable_all_players(self);
    }

    fn save_devices_for_next_game(&mut self, players: &[Option<usize>]) {
        let players: Vec<usize> = players.iter().copied().flatten().collect();
        Self::save_devices_for_next_game(self, &players);
    }

    fn saved_devices(&self) -> usize {
        self.manager.saved_devices_for_network.len()
    }

    fn players_alive(&self) -> usize {
        self.get_players_alive()
    }

    fn is_in_fight(&self) -> bool {
        self.manager.in_fight
    }

    fn is_in_lobby(&self) -> bool {
        Self::is_in_lobby(self)
    }

    fn last_map_number(&self) -> MapWrapper {
        self.manager.last_map_number.clone()
    }

    fn set_last_map_number(&mut self, map: MapWrapper) {
        self.manager.last_map_number = map;
    }

    fn begin_to_load_a_map(&mut self) {
        self.stop_the_travel_underway();
        self.manager.is_loading = true;
        self.level_selection.workshop_loader.last_map_needed_downloading = false;
    }

    fn network_all_players_died_but_one(&mut self, map: MapWrapper, winner: u8) {
        let winner = (winner != u8::MAX).then(|| usize::from(winner));
        Self::network_all_players_died_but_one(self, map, winner);
    }

    fn start_count_down(&mut self) {
        Self::start_count_down(self);
    }

    fn restart_game(&mut self) {
        self.show(OnScreen::Restarts);
    }

    fn start_match_without_a_flight(&mut self, map: MapWrapper) {
        self.start_match(map, false);
    }

    fn instantiate_player(&mut self, position: Vec3, euler_angles: Vec3) -> Option<usize> {
        if euler_angles != Vec3::ZERO {
            return None;
        }
        let player = self.brawl.join(&mut self.stage, position)?;
        self.brawl.fighters[player].controller.has_control = false;
        self.chat.managers.insert(player, ChatManager::awake(self.is_network_match()));
        Some(player)
    }

    fn seat_player(&mut self, player: usize, seat: usize) {
        self.controller_handler.players.retain(|before| before.player_id != seat);
        self.controller_handler.seat(player, seat, Device::Elsewhere(seat), true);
        self.brawl.fighters[player].set_collision(&mut self.stage, true);
    }

    fn take_local_control(&mut self, player: usize) {
        let device = self.manager.get_next_saved_device_for_network().unwrap_or(Device::Keyboard);
        self.brawl.take_local_control(player);
        if let Some(own) = self.controller_handler.player_mut(player) {
            own.device = device;
        }
    }

    fn revive_player(&mut self, player: usize) {
        Self::revive_player(self, player, true);
    }

    fn forced_die(&mut self, player: usize) {
        self.brawl.forced_die(&mut self.stage, player, self.realtime);
        network_player::flush_channels(self, player);
    }

    fn do_block(&mut self, player: usize) {
        self.brawl.do_block(&mut self.stage, player);
        self.show(OnScreen::Blocks { player });
    }

    fn pick_up_weapon(&mut self, player: usize, weapon_id: i32) {
        if let Ok(weapon) = usize::try_from(weapon_id) {
            self.brawl.hand_over(&mut self.stage, player, weapon);
        }
    }

    fn set_movement_ability(&mut self, player: usize, ability: i32) {
        if let Ok(ability) = usize::try_from(ability) {
            SetMovementAbility::set_ability(&mut self.brawl, player, ability);
        }
    }

    fn destroy_player(&mut self, player: usize) {
        self.remove_player(player);
    }

    fn stats_of(&self, player: usize) -> CharacterStats {
        self.brawl.fighters[player].stats
    }

    fn set_stats_of(&mut self, player: usize, stats: CharacterStats) {
        self.brawl.fighters[player].stats = stats;
    }

    fn instantiate_weapon(&mut self, weapon: WeaponToMake, position: Vec3, toward: Option<Vec3>) -> Option<Shared> {
        let weapon = self.weapon_to_make(weapon)?;
        let rotation = toward.map_or(Quat::IDENTITY, look_along);
        let made = self.brawl.drop_from_the_sky(&mut self.stage, weapon, position, rotation)?;
        self.meet_a_synced_object(Shared::Loose(made));
        Some(Shared::Loose(made))
    }

    fn instantiate_network_object(&mut self, index: u16, position: Vec3, euler_angles: Vec3) -> Option<Shared> {
        let place = Transform { position, rotation: from_euler_degrees(euler_angles.to_array()) };
        let made = match self.brawl.spawn(&mut self.stage, usize::from(index), place)? {
            Thing::Loose(body) => Shared::Loose(body),
            Thing::Device(device) => Shared::Device(device),
            Thing::Level(level) => {
                let nodes = self.brawl.levels.get(&level).map_or(vec![], Level::synced_nodes);
                nodes.into_iter().filter(|node| *node != 0).for_each(|node| {
                    self.meet_a_synced_object(Shared::Level(level, node));
                });
                Shared::Level(level, 0)
            }
        };
        self.meet_a_synced_object(made);
        Some(made)
    }

    fn init_network(&mut self, weapon: Shared, weapon_spawn_id: u16) {
        self.weapon_spawn_ids.insert(weapon, weapon_spawn_id);
    }

    /// The game destroys the component at the end of the frame, but gives the weapon a number through it before that.
    fn stop_syncing(&mut self, weapon: Shared) {
        self.stops_syncing.extend(self.syncables.contains_key(&weapon).then_some(weapon));
    }

    fn leap(&mut self, weapon: Shared, Leap { velocity, spin, fastest_spin }: Leap) {
        if let Shared::Loose(body) = weapon {
            self.brawl.leap(&mut self.stage, body, [velocity, spin], fastest_spin);
        }
    }

    fn change_to_present(&mut self, weapon: Shared) {
        if let Shared::Loose(body) = weapon {
            Self::change_to_present(self, body);
        }
    }

    fn weapon_facts(&self, weapon: Shared) -> WeaponFacts {
        const NO_WEAPON: WeaponFacts = WeaponFacts { id: 0, movement_ability: None, is_unending: false };
        let part = match weapon {
            Shared::Loose(body) => self.brawl.loose.get(&body).and_then(|loose| {
                let ability = loose.pick_up.send_the_movement_ability;
                Some((i32::try_from(loose.weapon).ok()?, ability, loose.pick_up.un_ending))
            }),
            Shared::Part(node) => self.brawl.levels.get(&MAP).and_then(|map| {
                map.tree.nodes[node].parts.iter().find_map(|part| match part {
                    Part::WeaponPickup { id, unending, send_the_movement_ability, .. } => {
                        Some((*id, *send_the_movement_ability, *unending))
                    }
                    _ => None,
                })
            }),
            _ => None,
        };
        part.map_or(NO_WEAPON, |(id, ability, is_unending)| WeaponFacts {
            id,
            movement_ability: ability.and_then(|ability| i32::try_from(ability).ok()),
            is_unending,
        })
    }

    fn destroy(&mut self, object: Shared) {
        self.doomed.push(object);
    }

    fn set_map_data(&mut self, node: usize, state: &[u8]) {
        if let Some(map) = self.brawl.levels.get_mut(&MAP) {
            map.follow_the_host(&mut self.stage, node, state);
        }
    }

    fn get_map_data(&self, node: usize) -> Option<Vec<u8>> {
        self.brawl.levels.get(&MAP)?.state_of(node).map(State::to_bytes)
    }

    fn recieve_map_info(&mut self, info: &[u8]) {
        if let Some(map) = self.brawl.levels.get_mut(&MAP) {
            Level::hear_a_map_info(map, &mut self.stage, info);
        }
    }

    fn find_weapon_id(&self, weapon: Shared) -> Option<u8> {
        let name = match weapon {
            Shared::Loose(body) => format!("Gun{}", self.brawl.loose.get(&body)?.weapon),
            Shared::Part(node) => self.brawl.levels.get(&MAP)?.tree.nodes[node].name.clone(),
            _ => return None,
        };
        Some(self.files.pack.weapon_tiers.find_weapon_id_by_name(&name))
    }

    fn sync_index_of(&self, weapon: Shared) -> u16 {
        self.syncables.get(&weapon).map_or(0, |own| own.index)
    }

    fn has_a_box(&self) -> bool {
        self.box_that_closes.is_some()
    }

    fn play_box_animation(&mut self) {
        self.play_the_animation_of_the_box();
    }

    fn box_joined(&mut self) {
        self.joining.joined();
    }

    fn start_loading_at_a_box(&mut self) {
        self.start_loading();
    }

    fn init_the_ui(&mut self) {
        self.show(OnScreen::PlayersChange);
    }

    fn let_the_text_stay(&mut self) {
        self.show(OnScreen::TextStays);
    }

    fn update_the_ui(&mut self) {
        self.show(OnScreen::PlayersChange);
    }

    fn refresh_win_texts(&mut self) {
        self.show(OnScreen::WinTextsChange);
    }

    fn load_for_seconds(&mut self, seconds: f32) {
        self.show(OnScreen::LoadsForSeconds(seconds));
    }

    fn stop_loading(&mut self) {
        self.show(OnScreen::StopsLoading);
    }

    fn load_then_fail(&mut self, error: ConnectionErrorType, extra: String) {
        self.load_screen_then_fail(error, extra);
    }

    fn go_back(&mut self) {
        self.go_back_from_the_online_room();
    }

    fn set_lever_active(&mut self) {
        self.set_the_host_lever_active();
    }

    fn remove_all_local_maps_from_workshop_cycle(&mut self) {
        LevelSelection::remove_all_local_maps_from_workshop_cycle(&mut self.map_selection_handler);
    }

    fn all_custom_maps_active(&self) -> Vec<u64> {
        LevelSelection::get_all_custom_maps_active(&self.map_selection_handler)
    }

    fn new_map_cycle_loaded(&mut self, maps: &[u64], then: AfterTheDownload) -> bool {
        let mut items = InThePack { pack: &self.files.pack, wanted: vec![] };
        let loader = &mut self.level_selection.workshop_loader;
        let needs = loader.new_map_cycle_loaded(maps, Some(then), false, &mut items);
        let (wanted, requests) = (items.wanted, loader.take_requests());
        for request in requests {
            self.show_what_the_loader_does(request);
        }
        if needs {
            self.show(OnScreen::LoadsMaps { maps: wanted, then });
        }
        needs
    }

    fn options_data(&self) -> [u8; 4] {
        self.options.get_options_data(&self.preferences)
    }

    fn default_settings(&mut self) {
        self.options.default_settings();
    }

    fn network_options_changed(&mut self, data: &[u8]) -> Option<()> {
        self.options.network_options_changed(data)
    }

    fn network_map_changed(&mut self, maps: u8) {
        self.options.network_map_changed(maps);
    }

    fn ask_steam(&mut self, request: SteamRequest) -> bool {
        self.steam_requests.push(request);
        true
    }

    fn random_range(&mut self, from: i32, to: i32) -> i32 {
        self.stage.random.range(from, to)
    }
}

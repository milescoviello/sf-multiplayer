use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

use sf_characters::{Brawl, Damage, Event, HealthHandler, Input, Limb, Moment, START, SetMovementAbility};
use sf_maps::{StartScene, UnityRandom};
use sf_physics::BodyId;
use sf_physics::math::{Transform, Vec3};
use sf_stage::{Level, PictureNoise, Stage};
use sf_world::GameFiles;

use crate::aspect_fix::AspectFix;
use crate::callback::Thrown;
use crate::chat_manager::Chat;
use crate::controller_handler::{ControllerHandler, Device, MAX_PLAYERS};
use crate::crown::Crown;
use crate::elsewhere::OnScreen;
use crate::game_manager::GameManager;
use crate::hoard_handler::HoardHandler;
use crate::host_lever_handler::{HostLeverHandler, host_lever_in};
use crate::level_selection::LevelSelection;
use crate::map_info_syncable_base::MapInfoSyncableBase;
use crate::map_selection_handler::{MapSelectionHandler, MapSelectionMenu};
use crate::map_wrapper::MapWrapper;
use crate::matchmaking_handler;
use crate::multiplayer_manager::elsewhere::ConnectionErrorType;
use crate::multiplayer_manager::{MultiplayerManager, Shared, joining};
use crate::network_player::NetworkPlayer;
use crate::network_player::packages::ProjectilePackages;
use crate::network_syncable_object::NetworkSyncableObject;
use crate::online_box::{Joining, OnlineBox};
use crate::online_room::OnlineRoom;
use crate::options_holder::{OptionsHolder, Preferences};
use crate::play_test::PlayTest;
use crate::stat_level::StatLevel;
use crate::steam::SteamRequest;
use crate::time_handler::TimeHandler;
use crate::time_manager::TimeManager;
use crate::travel::Moving;
use crate::weapon_selection_handler::WeaponSelectionHandler;
use crate::workshop_maps_loader::WorkshopMapsLoader;

#[derive(Clone, Debug, Default)]
pub struct Controls {
    pub pressed: Vec<Device>,
    pub inputs: Vec<(Device, Input)>,
}

#[derive(Clone, Copy, Debug)]
pub struct Passed {
    pub seconds: f32,
    pub unscaled_seconds: f32,
    pub realtime_seconds: f32,
    pub pause_time: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Happening {
    Won { winner: Option<usize>, text: Option<usize>, sound: usize, unscaled_seconds: f32 },
    MapSizeChanges { scale: f32 },
    MapIsThere { scene: u32 },
    WhatGoesWithTheLevelShrinks,
    OldMapLeaves,
    MapComes,
    MapInfoHides,
    ReadyUp,
    MatchEnds { is_network_match: bool, is_custom_match: bool },
    OffersToSubscribe,
    MapInfoChanges { map: MapWrapper },
    Counts { digit: usize },
    LeftATrail { player: usize },
    OnScreen(OnScreen),
}

#[derive(Clone, Copy)]
pub(crate) enum Opens {
    StartScene { seed: i32 },
    PlayTest,
}

#[derive(Clone)]
pub struct Game {
    pub files: Arc<GameFiles>,
    pub stage: Stage,
    pub brawl: Brawl,
    pub options: OptionsHolder,
    pub preferences: Preferences,
    pub time: TimeHandler,
    pub manager: GameManager,
    pub hoard_handler: HoardHandler,
    pub controller_handler: ControllerHandler,
    pub level_selection: LevelSelection,
    pub map_selection_handler: MapSelectionHandler,
    pub weapon_selection_handler: WeaponSelectionHandler,
    pub online_room: OnlineRoom,
    pub online_boxes: Vec<OnlineBox>,
    pub host_lever_handler: HostLeverHandler,
    pub multiplayer_manager: MultiplayerManager,
    pub network_players: BTreeMap<usize, NetworkPlayer>,
    pub chat: Chat,
    pub syncables: BTreeMap<Shared, NetworkSyncableObject>,
    pub steam_requests: Vec<SteamRequest>,
    pub thrown: Vec<Thrown>,
    pub(crate) projectile_packages: BTreeMap<usize, ProjectilePackages>,
    pub(crate) numbers_of_new_snakes: BTreeMap<usize, VecDeque<u16>>,
    pub(crate) weapon_spawn_ids: BTreeMap<Shared, u16>,
    pub(crate) all_rigid_bodies: BTreeMap<Shared, Vec<BodyId>>,
    pub(crate) rigid_body_indexes: BTreeMap<BodyId, u8>,
    pub(crate) map_info_syncables: Vec<MapInfoSyncableBase>,
    pub(crate) doomed: Vec<Shared>,
    pub(crate) stops_syncing: Vec<Shared>,
    pub(crate) news_heard: usize,
    pub(crate) bursts_heard: usize,
    pub(crate) box_that_closes: Option<usize>,
    pub(crate) joining: Joining,
    pub crown: Crown,
    pub stat_level: Option<StatLevel>,
    pub(crate) stat_level_at: Option<(u64, usize)>,
    pub is_paused: bool,
    pub mouse_is_over_the_window: bool,
    pub happened: Vec<Happening>,
    pub events: Vec<(usize, Event)>,
    /// The game sets the lines of a player before it moves them to the next map in the same frame.
    pub places_before_the_flight: Vec<(usize, [Transform; Limb::ALL.len()])>,
    pub picture_noise: PictureNoise,
    pub camera: AspectFix,
    pub(crate) realtime: f64,
    pub(crate) realtime_seconds: f32,
    pub(crate) unscaled_seconds: f32,
    pub stopped_clock: Option<i64>,
    pub play_test: Option<PlayTest>,
    unfinished_seconds: Option<f32>,
    has_ended_the_last_frame: bool,
    pub clock: TimeManager,
}

impl Game {
    pub fn new(files: Arc<GameFiles>, seed: i32) -> Result<Self, String> {
        Self::with_levels(files, seed, WorkshopMapsLoader::default())
    }

    pub fn with_levels(files: Arc<GameFiles>, seed: i32, workshop_loader: WorkshopMapsLoader) -> Result<Self, String> {
        Self::open(files, Opens::StartScene { seed }, workshop_loader)
    }

    pub(crate) fn open(
        files: Arc<GameFiles>,
        opens: Opens,
        workshop_loader: WorkshopMapsLoader,
    ) -> Result<Self, String> {
        let start = files.pack.start.as_ref().ok_or("the game files have no start scene")?;
        let mut stage = Stage::new(&files.pack.physics);
        stage.scene.number_from_zero();
        stage.has_played = true;
        let mut brawl = Brawl::new(files.anatomy.clone());
        (brawl.is_fight_on, brawl.is_in_the_menu, brawl.ends_with_the_last_one) = (false, true, true);
        if let Opens::StartScene { seed } = opens {
            stage.random = UnityRandom::new(seed);
            brawl.open_the_start_scene(&mut stage, start);
        }
        let mut level_selection = LevelSelection::new(files.pack.levels.clone());
        level_selection.workshop_loader = workshop_loader;
        let (categories, menu) = (&files.pack.map_categories, MapSelectionMenu::default());
        let map_selection_handler = MapSelectionHandler::start(
            "",
            categories,
            menu,
            &level_selection,
            &level_selection.workshop_loader.all_local_levels,
        )?;
        let door = match opens {
            Opens::StartScene { .. } => brawl.place_of_the_level(START, start.door as usize),
            Opens::PlayTest => Some(Vec3::ZERO),
        };
        let door = door.ok_or("the start scene has no door")?;
        Ok(Self {
            manager: GameManager::new(&start.travel),
            hoard_handler: HoardHandler::default(),
            map_selection_handler,
            weapon_selection_handler: WeaponSelectionHandler::of_the_game(&files.pack, "", [[0.0; 4]; 2])?,
            online_room: OnlineRoom::new(door),
            online_boxes: start.online_boxes.iter().copied().map(OnlineBox::new).collect(),
            host_lever_handler: HostLeverHandler::new(host_lever_in(start).is_some_and(|own| own.is_on)),
            multiplayer_manager: MultiplayerManager::with_spawnables(&brawl.anatomy.makes.spawnables),
            network_players: BTreeMap::new(),
            chat: Chat::default(),
            syncables: BTreeMap::new(),
            steam_requests: vec![],
            thrown: vec![],
            projectile_packages: BTreeMap::new(),
            numbers_of_new_snakes: BTreeMap::new(),
            weapon_spawn_ids: BTreeMap::new(),
            all_rigid_bodies: BTreeMap::new(),
            rigid_body_indexes: BTreeMap::new(),
            map_info_syncables: vec![],
            doomed: vec![],
            stops_syncing: vec![],
            news_heard: 0,
            bursts_heard: 0,
            box_that_closes: None,
            joining: Joining::default(),
            stage,
            brawl,
            options: OptionsHolder::default(),
            preferences: Preferences::new(),
            time: TimeHandler::default(),
            controller_handler: ControllerHandler::default(),
            level_selection,
            crown: Crown::default(),
            stat_level: None,
            stat_level_at: None,
            is_paused: false,
            mouse_is_over_the_window: false,
            happened: vec![],
            events: vec![],
            places_before_the_flight: vec![],
            picture_noise: PictureNoise::default(),
            camera: AspectFix::default(),
            realtime: 0.0,
            realtime_seconds: 0.0,
            unscaled_seconds: 0.0,
            stopped_clock: None,
            play_test: None,
            unfinished_seconds: None,
            has_ended_the_last_frame: false,
            clock: TimeManager::new(files.pack.physics.step_seconds),
            files,
        })
    }

    fn scene_with_the_intro(&mut self) -> Option<(&mut Level, &mut Stage, usize)> {
        let scene = self.brawl.levels.get_mut(&START)?;
        let intro = scene.tree.nodes.iter().position(|node| node.name == "Intro")?;
        Some((scene, &mut self.stage, intro))
    }

    pub(crate) fn show_the_intro(&mut self) {
        if let Some((scene, stage, intro)) = self.scene_with_the_intro() {
            scene.act_at(stage, intro, 0.0, |moment| moment.set_active(intro, true));
        }
    }

    pub(crate) fn say_the_intro_has_run_for(&mut self, seconds: f32) {
        if let Some((scene, stage, intro)) = self.scene_with_the_intro() {
            scene.set_counters_under(stage, intro, seconds);
        }
    }

    pub fn start_scene(&self) -> Option<&StartScene> {
        self.files.pack.start.as_ref()
    }

    pub fn passed_in(&self, unscaled_seconds: f32) -> Passed {
        let seconds = unscaled_seconds * self.time.time_scale;
        Passed { seconds, unscaled_seconds, realtime_seconds: unscaled_seconds, pause_time: self.time.pause_time }
    }

    pub fn frame(&mut self, unscaled_seconds: f32, controls: &Controls) {
        let passed = self.passed_in(unscaled_seconds);
        self.fixed_update(&passed);
        self.update(&passed, controls);
        self.late_update();
    }

    pub fn fixed_update(&mut self, passed: &Passed) {
        self.end_the_last_frame();
        self.has_ended_the_last_frame = false;
        self.manager.routines_to_resume = self.manager.routines.len();
        self.realtime += f64::from(passed.realtime_seconds);
        self.realtime_seconds = passed.realtime_seconds;
        self.stage.realtime_seconds = Some(passed.realtime_seconds);
        self.load_the_scene_asked_for();
        self.start_what_was_made();
        self.pass_the_fixed_steps(passed);
        self.unscaled_seconds = passed.unscaled_seconds;
        self.chat.field.on_update_selected(self.realtime as f32);
    }

    /// What happens at the end of a frame is not drawn before the next one.
    pub(crate) fn end_the_last_frame(&mut self) {
        if !std::mem::replace(&mut self.has_ended_the_last_frame, true) {
            self.forget_the_last_frame();
            self.end_of_frame();
        }
    }

    fn forget_the_last_frame(&mut self) {
        self.happened.clear();
        self.events.clear();
        self.places_before_the_flight.clear();
        self.brawl.bursts.clear();
        self.brawl.blasts.clear();
        self.brawl.scorches.clear();
        self.brawl.news.clear();
        (self.news_heard, self.bursts_heard) = (0, 0);
        self.steam_requests.clear();
        self.thrown.clear();
    }

    fn pass_the_fixed_steps(&mut self, passed: &Passed) {
        self.clock.pass(passed.seconds, passed.unscaled_seconds);
        while self.clock.step_fixed_time(self.time.time_scale) {
            self.unscaled_seconds = self.clock.fixed_unscaled_delta_time;
            self.brawl.put_objects_back_to_their_bodies(&mut self.stage);
            self.move_the_maps();
            self.tell_the_fight_what_is_on();
            self.fixed_update_the_network_players();
            self.brawl.step(&mut self.stage);
            self.hear_the_events();
            self.camera.fixed_update(None);
        }
    }

    pub fn hurt(&mut self, player: usize, damage: f32, damager: Option<usize>) {
        self.tell_the_fight_what_is_on();
        let damage = Damage { damager, ..Damage::by_nobody(damage) };
        HealthHandler::take_damage(&mut self.brawl, &mut self.stage, player, damage);
        self.hear_the_events();
    }

    pub fn hand_over(&mut self, player: usize, weapon: usize) {
        self.tell_the_fight_what_is_on();
        self.brawl.hand_over(&mut self.stage, player, weapon);
        self.hear_the_events();
    }

    pub fn fly(&mut self, player: usize, ability: usize) {
        self.tell_the_fight_what_is_on();
        SetMovementAbility::set_ability(&mut self.brawl, player, ability);
        self.hear_the_events();
    }

    /// Unity looks for what lies under the mouse before every `Update` while the mouse is over the window. The ray meets
    /// nothing that matters, but the engine brings its list of shapes up to date for it.
    fn let_the_mouse_cast_its_ray(&mut self) {
        if self.mouse_is_over_the_window {
            self.stage.scene.update_who_was_placed();
        }
    }

    pub fn update(&mut self, &Passed { seconds, .. }: &Passed, controls: &Controls) {
        self.brawl.levels.values_mut().for_each(|level| level.begin_a_frame(seconds));
        self.let_the_mouse_cast_its_ray();
        self.brawl.show_objects_between_steps(&mut self.stage, self.clock.share_of_a_step());
        self.listen_to_the_others();
        let are_presses_lost = self.were_the_buttons_read_already();
        for (device, input) in &controls.inputs {
            if let Some(player) = self.controller_handler.players.iter_mut().find(|player| player.device == *device) {
                player.input = if are_presses_lost { input.without_new_presses() } else { *input };
            }
        }
        if let Some(play_test) = &mut self.play_test {
            play_test.update(seconds);
        } else {
            self.update_what_only_a_match_has(seconds);
        }
        for player in &self.controller_handler.players {
            self.brawl.fighters[player.fighter].input = player.input;
        }
        self.tell_the_fight_what_is_on();
        if self.play_test.is_none() {
            self.update_the_online_boxes(seconds);
            self.update_the_host_lever();
        }
        self.brawl.steam_stats.update();
        self.multiplayer_manager.packet_handler.statistics.update(seconds);
        let moment = Moment { seconds, real_seconds: self.unscaled_seconds };
        self.update_the_fight(moment);
        self.move_the_players(seconds, false);
        let sequence_began = self.when_the_map_sequence_began().unwrap_or(u64::MAX);
        self.brawl.go_on_grabbing(&mut self.stage, 0..sequence_began);
        self.hear_the_events();
        if !are_presses_lost && self.play_test.is_none() {
            self.let_players_join(&controls.pressed);
        }
        self.go_on_with_the_routines();
        self.brawl.go_on_grabbing(&mut self.stage, sequence_began..u64::MAX);
        joining::go_on(self, seconds);
        self.move_the_players(seconds, true);
        self.update_the_stat_level(seconds);
        self.unfinished_seconds = Some(seconds);
    }

    fn update_what_only_a_match_has(&mut self, seconds: f32) {
        self.update_the_manager(seconds);
        if let Some(door) = self.start_scene().map(|start| start.door as usize) {
            self.update_the_online_room(door, seconds);
        }
        self.time.update(&mut self.stage.scene);
        self.update_the_maps(seconds);
    }

    fn update_the_fight(&mut self, moment: Moment) {
        let underway = self.brawl.start_the_update(&mut self.stage, moment);
        for player in 0..self.brawl.fighters.len() {
            self.brawl.update_up_to_the_controller(&mut self.stage, player, &underway);
            self.update_a_network_player(player);
            self.brawl.update_from_the_controller_on(&mut self.stage, player, &underway);
            self.update_a_chat_manager(player, moment.seconds);
        }
        self.update_the_synced_objects(moment.seconds);
        self.brawl.finish_the_update(&mut self.stage, underway);
    }

    /// The game reads the buttons once more when a map has loaded, before any player looks at them. What was pressed since
    /// the last frame is no new press after that.
    fn were_the_buttons_read_already(&self) -> bool {
        self.happened.iter().any(|happening| matches!(happening, Happening::MapIsThere { .. }))
    }

    fn late_update_the_controllers(&mut self) {
        let is_a_guest = self.is_network_match() && !self.multiplayer_manager.is_server();
        let seconds = self.unfinished_seconds.unwrap_or_default();
        for player in self.players() {
            let fighter = &mut self.brawl.fighters[player];
            if fighter.is_active && fighter.controller.late_update(is_a_guest, seconds) {
                self.kick_my_self();
            }
        }
    }

    fn kick_my_self(&mut self) {
        matchmaking_handler::disconnect(self, false);
        self.load_screen_then_fail(ConnectionErrorType::Kicked, String::new());
    }

    pub fn late_update(&mut self) {
        self.brawl.resume_coroutines(&mut self.stage);
        self.hear_the_events();
        self.brawl.late_update(&mut self.stage);
        self.late_update_the_controllers();
        self.late_update_the_synced_objects();
        self.chat.field.go_on_blinking();
        self.chat.field.late_update();
        self.picture_noise = self.stage.draw_the_noise_of_the_picture();
    }

    /// The engine draws a frame before its end, so a frame ends when the next one begins.
    pub fn end_of_frame(&mut self) {
        let Some(seconds) = self.unfinished_seconds.take() else { return };
        self.brawl.end_of_frame(&mut self.stage);
        self.hear_the_events();
        self.end_the_frame_of_the_maps(seconds);
        self.chat.field.end_of_frame();
    }

    pub(crate) fn note_the_places_before_the_flight(&mut self, moving: &[Moving]) {
        let place = |player: usize| {
            let bodies = &self.brawl.fighters[player].bodies;
            (player, Limb::ALL.map(|limb| self.stage.scene.place_of_the_object(bodies[limb as usize])))
        };
        let places: Vec<_> = moving.iter().map(|moving| place(moving.player)).collect();
        self.places_before_the_flight.extend(places);
    }

    fn tell_the_fight_what_is_on(&mut self) {
        self.brawl.is_fight_on = self.manager.in_fight;
        self.brawl.end_of_the_round = self.end_of_the_round();
        self.brawl.realtime_seconds = Some(self.realtime_seconds);
        self.brawl.is_in_the_menu = self.manager.still_in_menu;
        (self.brawl.is_paused, self.brawl.pause_time) = (self.is_paused, self.time.pause_time);
        self.brawl.seats = if self.is_network_match() { MAX_PLAYERS } else { self.controller_handler.players.len() };
        self.brawl.health_options = self.options.health();
        self.brawl.picks_up_with_full_hands = self.options.pickup == 1;
        self.brawl.time_scale = self.time.time_scale;
        self.stage.side = self.side();
        self.brawl.ends_with_the_last_one = !self.is_network_match();
        self.brawl.time_since_level_load = self.clock.time as f32;
        self.brawl.connected_players = self.connected_players();
        let here = self.network_players.keys().filter(|player| self.brawl.fighters[**player].controller.has_control);
        let here: Vec<usize> = here.copied().collect();
        for level in self.brawl.levels.values_mut() {
            level.is_in_the_menu = self.manager.still_in_menu;
            level.plays_here.clone_from(&here);
        }
    }

    fn hear_the_events(&mut self) {
        let fighters = self.brawl.fighters.iter_mut().enumerate();
        let heard = fighters.flat_map(|(index, fighter)| fighter.events.drain(..).map(move |event| (index, event)));
        let mut heard: Vec<(usize, Event)> = heard.collect();
        let has_a_new_boss = heard.iter().any(|(_, event)| *event == Event::BecameTheBoss);
        if has_a_new_boss {
            self.count_everyone_as_alive();
        }
        self.tell_what_happened();
        for (player, event) in &heard {
            self.tell_the_others(*player, event);
            match event {
                Event::Died => self.kill_player(*player),
                Event::FellOut { .. } => self.count_a_fall_out(),
                _ => {}
            }
        }
        self.events.append(&mut heard);
    }
}

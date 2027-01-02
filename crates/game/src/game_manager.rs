use std::collections::BTreeSet;

use sf_characters::{CountDown, EAchievement, EndOfTheRound};
use sf_maps::Travel;
use sf_physics::BodyId;
use sf_physics::math::{Quat, Vec3, vec3};
use sf_physics::script::clamp;

use crate::controller_handler::Device;
use crate::elsewhere::OnScreen;
use crate::game::{Game, Happening};
use crate::map_wrapper::{MapType, MapWrapper};
use crate::matchmaking_handler;
use crate::options_holder::WeaponsSpawn;
use crate::travel::{Maps, Moving, Routine};

#[cfg(test)]
mod end_of_a_round;

const FIRST_SCENE: u32 = 0;

#[derive(Clone)]
pub struct GameManager {
    pub in_fight: bool,
    pub still_in_menu: bool,
    pub players_alive: Vec<usize>,
    pub last_winner: Option<usize>,
    pub last_map_number: MapWrapper,
    pub match_time: f32,
    pub is_loading: bool,
    pub last_applied_scale: f32,
    pub saved_devices_for_network: Vec<Option<Device>>,
    pub seconds_before_suddendeath: f32,
    pub(crate) maps: Maps,
    pub(crate) routines: Vec<Routine>,
    pub(crate) routines_to_resume: usize,
    pub(crate) moving: Vec<Moving>,
    pub(crate) dont_spawn_items: bool,
    pub(crate) extra_spawn_weapon_time: f32,
    pub random_weapon_counter: f32,
    pub presents: BTreeSet<BodyId>,
    spawned_last_weapon_on_left_side: bool,
    has_shown_the_win_text: bool,
    count_down: CountDown,
    pub is_wait_text_shown: bool,
    pub(crate) playing_countdown: bool,
    pub(crate) error_text_is_awake: bool,
}

impl GameManager {
    pub(crate) fn new(travel: &Travel) -> Self {
        const NEVER_BEFORE_THE_FIRST_FIGHT: f32 = 99.0;
        Self {
            in_fight: false,
            still_in_menu: true,
            players_alive: vec![],
            last_winner: None,
            last_map_number: MapWrapper::of_scene(FIRST_SCENE),
            match_time: 0.0,
            is_loading: false,
            last_applied_scale: 1.0,
            saved_devices_for_network: vec![],
            seconds_before_suddendeath: 0.0,
            maps: Maps::new(travel),
            routines: vec![],
            routines_to_resume: 0,
            moving: vec![],
            dont_spawn_items: false,
            extra_spawn_weapon_time: 0.0,
            random_weapon_counter: NEVER_BEFORE_THE_FIRST_FIGHT,
            presents: BTreeSet::new(),
            spawned_last_weapon_on_left_side: false,
            has_shown_the_win_text: false,
            count_down: CountDown::default(),
            is_wait_text_shown: false,
            playing_countdown: false,
            error_text_is_awake: false,
        }
    }

    pub fn maps_position(&self) -> Vec3 {
        self.maps.holder.position
    }

    pub fn get_next_saved_device_for_network(&mut self) -> Option<Device> {
        let saved = &mut self.saved_devices_for_network;
        if saved.len() <= 1 {
            return None;
        }
        saved.iter_mut().find_map(Option::take)
    }

    pub(crate) fn forget_player(&mut self, player: usize) {
        self.moving.retain(|moving| moving.player != player);
        self.last_winner = self.last_winner.filter(|winner| *winner != player);
    }
}

impl Game {
    pub(crate) fn update_the_manager(&mut self, seconds: f32) {
        if self.manager.in_fight {
            self.manager.random_weapon_counter -= seconds;
        }
        if self.manager.random_weapon_counter < 0.0 {
            self.spawn_random_weapon();
        }
        let is_match_on = self.manager.in_fight && !self.manager.still_in_menu;
        self.manager.match_time = if is_match_on { self.manager.match_time + seconds } else { 0.0 };
        self.hoard_handler.specific_number = self.bots_for_the_sudden_death();
    }

    fn bots_for_the_sudden_death(&self) -> i32 {
        const ONE_MORE_EVERY: f64 = 10.0;
        let GameManager { match_time, seconds_before_suddendeath, .. } = self.manager;
        let bots = ((f64::from(match_time) - f64::from(seconds_before_suddendeath)) / ONE_MORE_EVERY) as f32;
        clamp(bots, 0.0, self.options.bots as f32) as i32
    }

    fn spawn_random_weapon(&mut self) {
        const WIDEST: f32 = 8.0;
        const HEIGHT: f32 = 11.0;
        const ANOTHER_ONE_ABOVE: f32 = 0.9;
        loop {
            let is_guest = self.is_network_match() && !self.multiplayer_manager.is_server();
            if self.manager.dont_spawn_items || self.options.weapons_spawn == WeaponsSpawn::NEVER || is_guest {
                return;
            }
            if let Some([soonest, latest]) = self.options.weapons_spawn.next() {
                self.manager.random_weapon_counter = self.stage.random.between(soonest, latest);
            }
            self.manager.random_weapon_counter += self.manager.extra_spawn_weapon_time;
            let along = self.stage.random.between(0.0, WIDEST);
            let is_left = std::mem::take(&mut self.manager.spawned_last_weapon_on_left_side);
            self.manager.spawned_last_weapon_on_left_side = !is_left;
            let height = HEIGHT * self.manager.last_applied_scale;
            let at = vec3(0.0, height, if is_left { -along } else { along });
            let Some(weapon) = self.weapon_selection_handler.get_random_weapon_index(&mut self.stage.random) else {
                return;
            };
            if self.is_network_match() {
                let as_present = self.spawns_presents();
                self.multiplayer_manager.spawn_weapon(weapon, at, as_present);
            } else {
                self.drop_a_weapon(weapon, at);
            }
            if self.stage.random.value() <= ANOTHER_ONE_ABOVE {
                return;
            }
        }
    }

    fn drop_a_weapon(&mut self, weapon: u8, at: Vec3) {
        let made = self.brawl.drop_from_the_sky(&mut self.stage, usize::from(weapon), at, Quat::IDENTITY);
        if let Some(body) = made.filter(|_| self.spawns_presents()) {
            self.change_to_present(body);
        }
        let spawned = made.map(|body| self.stage.scene.reference_to(body));
        self.brawl.spawned_weapons.extend(spawned);
    }

    pub fn change_to_present(&mut self, body: BodyId) {
        self.brawl.change_to_present(&mut self.stage, body);
        self.manager.presents.insert(body);
    }

    pub fn spawns_presents(&self) -> bool {
        const SCENES_WITH_PRESENTS: std::ops::RangeInclusive<u32> = 104..=124;
        self.manager.last_map_number.scene().is_some_and(|scene| SCENES_WITH_PRESENTS.contains(&scene))
    }

    pub fn is_in_lobby(&self) -> bool {
        self.manager.last_map_number.scene() == Some(FIRST_SCENE)
    }

    pub(crate) fn revive_player(&mut self, player: usize, new_map: bool) {
        const TOO_SOON: f64 = 1.0;
        let has_died_first = self.brawl.fighters[player].health_handler.first_death_flag;
        self.brawl.fighters[player].revive();
        self.set_active(player, true);
        if !has_died_first {
            self.manager.players_alive.push(player);
        } else if new_map {
            let fighter = &mut self.brawl.fighters[player];
            if fighter.health_handler.died_within_seconds(self.realtime, TOO_SOON) {
                fighter.info.is_dead = true;
            } else {
                fighter.health_handler.first_death_flag = false;
            }
        }
        self.show(OnScreen::WinTextsChange);
    }

    pub(crate) fn count_everyone_as_alive(&mut self) {
        self.manager.players_alive.clear();
        for player in self.players() {
            self.set_active(player, true);
            if !self.brawl.fighters[player].health_handler.first_death_flag {
                self.manager.players_alive.push(player);
            }
        }
    }

    pub(crate) fn revive_all_players(&mut self) {
        self.manager.players_alive.clear();
        for player in self.players() {
            self.revive_player(player, true);
        }
    }

    pub(crate) fn players(&self) -> Vec<usize> {
        self.controller_handler.players.iter().map(|player| player.fighter).collect()
    }

    pub(crate) fn kill_player(&mut self, player: usize) {
        if let Some(play_test) = &mut self.play_test {
            play_test.end_after_a_death();
            return;
        }
        self.manager.players_alive.retain(|alive| *alive != player);
        self.count_the_kill(player);
        let is_left = |alive: &usize| !self.brawl.fighters[*alive].info.is_dead;
        let left: Vec<usize> = self.manager.players_alive.iter().copied().filter(is_left).collect();
        let (left, controller) = (left.len(), left.last().copied());
        if left <= 1 && self.is_network_match() {
            if self.multiplayer_manager.is_server() && self.change_the_map_for_everyone(controller).is_none() {
                return;
            }
        } else if left <= 1 {
            let now = self.brawl.fighters[player].random_at_its_death.take();
            let now = now.map(|then| std::mem::replace(&mut self.stage.random, then));
            self.all_but_one_players_died();
            self.stage.random = now.unwrap_or_else(|| self.stage.random.clone());
        }
        let own = &mut self.brawl.fighters[player];
        own.controller.on_death();
        own.stats.deaths += 1;
    }

    fn count_the_kill(&mut self, player: usize) {
        let damager = self.brawl.fighters[player].controller.damager;
        let is_a_player = |damager: &usize| {
            self.controller_handler.player(*damager).is_some() && !self.brawl.fighters[*damager].controller.is_ai
        };
        let Some(damager) = damager.filter(is_a_player) else {
            self.brawl.fighters[player].stats.suicides += 1;
            return;
        };
        if self.crown.crown_barrer == Some(player) {
            self.crown.set_new_king(Some(damager));
            self.brawl.fighters[damager].stats.crown_steals += 1;
        }
        let enemy_is_ai = self.brawl.fighters[player].controller.is_ai;
        let since_level_load = self.brawl.time_since_level_load;
        let own = &mut self.brawl.fighters[damager];
        own.controller.on_killed_enemy(enemy_is_ai, since_level_load, &mut self.brawl.steam_stats);
        own.stats.kills += 1;
    }

    fn change_the_map_for_everyone(&mut self, controller: Option<usize>) -> Option<()> {
        const NOBODY_WINS: u8 = u8::MAX;
        const PLAYERS_TO_LEAVE_THE_LOBBY: i32 = 2;
        if self.manager.still_in_menu
            && self.multiplayer_manager.get_players_in_lobby(false) < PLAYERS_TO_LEAVE_THE_LOBBY
        {
            return None;
        }
        let next_level = self.get_next_level()?;
        let winner = controller.and_then(|controller| self.controller_handler.player(controller));
        let index_of_winner = winner.map_or(NOBODY_WINS, |winner| winner.player_id as u8);
        self.manager.last_winner = controller;
        self.multiplayer_manager.change_map(&next_level, index_of_winner);
        let is_custom_match = self.manager.last_map_number.map_type == MapType::CustomOnline as u8;
        self.happened.push(Happening::MatchEnds { is_network_match: true, is_custom_match });
        Some(())
    }

    fn get_next_level(&mut self) -> Option<MapWrapper> {
        let is_network_match = self.is_network_match();
        self.level_selection.get_next_level(&mut self.map_selection_handler, &mut self.stage.random, is_network_match)
    }

    pub fn get_players_alive(&self) -> usize {
        self.manager.players_alive.len()
    }

    pub fn kill_all_players(&mut self) -> usize {
        let alive = std::mem::take(&mut self.manager.players_alive);
        if !self.manager.saved_devices_for_network.is_empty() {
            return 0;
        }
        self.save_devices(&alive);
        for player in &alive {
            self.remove_player(*player);
        }
        alive.len()
    }

    pub fn count_as_alive_who_plays_here(&mut self, players_to_check: &[usize]) {
        let plays_here = |player: &usize| self.brawl.fighters[*player].controller.has_control;
        self.manager.players_alive = players_to_check.iter().copied().filter(plays_here).collect();
    }

    pub fn disable_all_players(&mut self) {
        for player in self.manager.players_alive.clone() {
            self.brawl.switch_off(&mut self.stage, player);
        }
    }

    pub fn save_devices_for_next_game(&mut self, players: &[usize]) {
        self.manager.saved_devices_for_network.clear();
        self.save_devices(players);
    }

    fn save_devices(&mut self, players: &[usize]) {
        let plays_here = |player: &&usize| self.brawl.fighters[**player].controller.has_control;
        let players = players.iter().filter(plays_here);
        let devices = players.map(|player| self.controller_handler.player(*player).map(|player| player.device));
        self.manager.saved_devices_for_network.extend(devices);
    }

    pub(crate) fn end_of_the_round(&self) -> EndOfTheRound {
        let is_left = |alive: &&usize| !self.brawl.fighters[**alive].info.is_dead;
        let draws = [
            true,
            !self.manager.has_shown_the_win_text,
            true,
            !self.level_selection.shows_the_statistics_next(self.is_network_match())
                && self.map_selection_handler.has_a_map(),
            self.options.weapons_spawn.first().is_some(),
        ];
        EndOfTheRound {
            players_alive: self.manager.players_alive.iter().filter(is_left).count(),
            draws: if self.is_network_match() { 0 } else { draws.into_iter().filter(|draws| *draws).count() },
        }
    }

    fn all_but_one_players_died(&mut self) {
        self.online_room.has_started = true;
        let winner = self.manager.players_alive.first().copied();
        let text = Some(self.get_random_win_text());
        self.draw_for_the_animation_of_the_win_text();
        let sound = self.get_random_win_clip();
        self.happened.push(Happening::Won { winner, text, sound, unscaled_seconds: self.unscaled_seconds });
        self.manager.last_winner = winner.or(self.manager.last_winner);
        let Some(next) = self.get_next_level() else { return };
        self.start_match(next, true);
        if let Some(winner) = winner {
            self.crown.set_new_king(Some(winner));
        }
        let is_custom_match = self.manager.last_map_number.map_type;
        let is_custom_match =
            [MapType::CustomLocal, MapType::CustomOnline].iter().any(|own| *own as u8 == is_custom_match);
        self.happened.push(Happening::MatchEnds { is_network_match: false, is_custom_match });
    }

    pub(crate) fn network_all_players_died_but_one(&mut self, next: MapWrapper, winner: Option<usize>) {
        self.online_room.has_started = true;
        self.multiplayer_manager.packet_handler.statistics.stop_recording();
        let winner = winner.and_then(|winner| self.controller_handler.player_with_id(winner));
        let winner = winner.map(|winner| winner.fighter);
        let text = winner.map(|winner| {
            self.crown.set_new_king(Some(winner));
            self.manager.last_winner = Some(winner);
            let text = self.get_random_win_text();
            self.draw_for_the_animation_of_the_win_text();
            text
        });
        let sound = self.get_random_win_clip();
        self.happened.push(Happening::Won { winner, text, sound, unscaled_seconds: self.unscaled_seconds });
        for player in self.players() {
            self.set_active(player, false);
        }
        self.start_match(next, true);
    }

    fn get_random_win_text(&mut self) -> usize {
        let texts = self.start_scene().map_or(0, |start| start.words_for_winners.len());
        self.stage.random.range(0, texts as i32) as usize
    }

    fn get_random_win_clip(&mut self) -> usize {
        let sounds = self.start_scene().map_or(0, |start| start.sounds_for_winners);
        self.stage.random.range(0, sounds as i32) as usize
    }

    fn draw_for_the_animation_of_the_win_text(&mut self) {
        if !std::mem::replace(&mut self.manager.has_shown_the_win_text, true) {
            self.stage.random.value();
        }
    }

    pub fn start_match(&mut self, next: MapWrapper, move_players: bool) {
        const SECONDS_BEFORE_SUDDENDEATH: f32 = 25.0;
        if self.manager.in_fight {
            self.on_match_ended();
        }
        self.unlock_what_the_last_winner_earned();
        if let Some(winner) = self.manager.last_winner {
            self.brawl.fighters[winner].stats.wins += 1;
            self.show(OnScreen::WinTextsChange);
        }
        self.enable_objects();
        self.manager.in_fight = false;
        if let Some([soonest, latest]) = self.options.weapons_spawn.first() {
            self.manager.random_weapon_counter = self.stage.random.between(soonest, latest);
        }
        self.manager.random_weapon_counter += self.manager.extra_spawn_weapon_time;
        self.manager.seconds_before_suddendeath = SECONDS_BEFORE_SUDDENDEATH;
        self.start_map_sequence(next, move_players);
        if self.is_network_match() {
            self.happened.push(Happening::OffersToSubscribe);
        }
    }

    fn on_match_ended(&mut self) {
        let has_control = |player: &usize| self.brawl.fighters[*player].controller.has_control;
        let is_won_here = self.manager.players_alive.first().is_some_and(has_control);
        if let Some(level) = self.manager.last_map_number.scene() {
            self.brawl.steam_stats.on_match_ended(level as i32, is_won_here);
        }
        self.brawl.on_match_ended(&self.manager.players_alive);
    }

    fn last_winner_is_here(&self) -> bool {
        self.manager.last_winner.is_some_and(|winner| self.brawl.fighters[winner].controller.has_control)
    }

    fn unlock_what_the_last_winner_earned(&mut self) {
        let players = self.players().len() as i32;
        if !self.last_winner_is_here() {
            return;
        }
        if players > 1 && self.brawl.steam_stats.deaths_by_falling() >= players - 1 {
            self.brawl.steam_stats.unlock_achievement(EAchievement::Walkover);
        }
        let map = self.manager.last_map_number.find(&self.files.pack);
        if map.is_some_and(|map| map.meta_data.iter().any(|own| own == "IceWorld")) {
            let scene = &self.stage.scene;
            let mut pieces = self.brawl.levels.values().flat_map(|level| level.which_pieces_are_held(scene)).peekable();
            if pieces.peek().is_some() && !pieces.any(|is_held| is_held) {
                self.brawl.steam_stats.unlock_achievement(EAchievement::IceAge);
            }
        }
    }

    pub(crate) fn count_a_fall_out(&mut self) {
        let is_over = !self.manager.in_fight && self.last_winner_is_here();
        let players = self.players().len() as i32;
        self.brawl.steam_stats.on_fall_out(|deaths| is_over && deaths >= players - 1);
    }

    pub(crate) fn connected_players(&self) -> Vec<Option<usize>> {
        let clients = self.multiplayer_manager.connected_clients.iter().flatten();
        clients.map(|client| client.player_object).collect()
    }

    pub(crate) fn start_countdown_after_seconds(&mut self, timer: f32) {
        const MAX_SECONDS_UNTIL_AUTO_START: f32 = 3.0;
        const SHOWS_THE_WAIT_TEXT_AFTER: f32 = 1.0;
        if timer >= MAX_SECONDS_UNTIL_AUTO_START {
            return self.start_count_down();
        }
        let timer = timer + self.unscaled_seconds;
        if self.manager.in_fight {
            self.manager.is_wait_text_shown = false;
            return;
        }
        if timer >= SHOWS_THE_WAIT_TEXT_AFTER && !self.manager.playing_countdown {
            self.manager.is_wait_text_shown = true;
        }
        self.manager.routines.push(Routine::StartCountdownAfterSeconds { timer });
    }

    pub fn start_count_down(&mut self) {
        const COUNTS_FOR: f64 = 1.0;
        self.manager.is_wait_text_shown = false;
        if std::mem::replace(&mut self.manager.playing_countdown, true) {
            return;
        }
        self.time.manager_time = 0.0;
        self.happened.push(Happening::MapInfoHides);
        if !self.manager.count_down.is_counting() {
            self.manager.routines.push(Routine::Count);
        }
        self.manager.count_down.countdown();
        self.manager.routines.push(Routine::CountDown { until: self.realtime + COUNTS_FOR });
    }

    pub(crate) fn count(&mut self) {
        let shown = self.manager.count_down.count(self.realtime, &mut self.stage.random);
        self.happened.extend(shown.into_iter().map(|digit| Happening::Counts { digit }));
        if self.manager.count_down.is_counting() {
            self.manager.routines.push(Routine::Count);
        }
    }

    pub fn restart_game(&mut self) {
        if self.is_network_match() {
            matchmaking_handler::disconnect(self, false);
        }
        self.show(OnScreen::Restarts);
        self.manager.still_in_menu = true;
        self.is_paused = false;
        self.manager.in_fight = false;
        self.manager.moving.clear();
        (self.time.time_scale, self.time.manager_time, self.time.pause_time) = (1.0, 1.0, 1.0);
        self.stage.has_played = true;
    }

    pub(crate) fn stop_the_countdown(&mut self) {
        (self.manager.playing_countdown, self.manager.is_wait_text_shown) = (false, false);
    }

    pub(crate) fn count_down(&mut self, until: f64) {
        if self.is_waiting(until) {
            self.manager.routines.push(Routine::CountDown { until });
            return;
        }
        (self.manager.in_fight, self.manager.playing_countdown) = (true, false);
        self.time.manager_time = 1.0;
    }

    fn enable_objects(&mut self) {
        let Some(start) = self.files.pack.start.as_ref() else { return };
        let Some(scene) = self.brawl.levels.get_mut(&sf_characters::START) else { return };
        for (nodes, is_on) in [(&start.enabled_on_start, true), (&start.disabled_on_start, false)] {
            for node in nodes {
                scene.switch(&mut self.stage, *node as usize, is_on);
            }
        }
    }
}

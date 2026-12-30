use std::collections::BTreeSet;

use sf_characters::{CountDown, EndOfTheRound};
use sf_maps::Travel;
use sf_physics::BodyId;
use sf_physics::math::{Quat, Vec3, vec3};

use crate::game::{Game, Happening};
use crate::level_selection::NextLevel;
use crate::options_holder::WeaponsSpawn;
use crate::travel::{Maps, Moving, Routine};

const FIRST_SCENE: u32 = 0;

#[derive(Clone)]
pub struct GameManager {
    pub in_fight: bool,
    pub still_in_menu: bool,
    pub players_alive: Vec<usize>,
    pub last_winner: Option<usize>,
    pub last_map_number: u32,
    pub match_time: f32,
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
    playing_countdown: bool,
}

impl GameManager {
    pub(crate) fn new(travel: &Travel) -> Self {
        const NEVER_BEFORE_THE_FIRST_FIGHT: f32 = 99.0;
        Self {
            in_fight: false,
            still_in_menu: true,
            players_alive: vec![],
            last_winner: None,
            last_map_number: FIRST_SCENE,
            match_time: 0.0,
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
        }
    }

    pub fn maps_position(&self) -> Vec3 {
        self.maps.holder.position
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
    }

    fn spawn_random_weapon(&mut self) {
        const WIDEST: f32 = 8.0;
        const HEIGHT: f32 = 11.0;
        const ANOTHER_ONE_ABOVE: f32 = 0.9;
        loop {
            let is_guest = self.is_network_match();
            if self.manager.dont_spawn_items || self.options.weapons_spawn == WeaponsSpawn::Never || is_guest {
                return;
            }
            if let Some([soonest, latest]) = self.options.weapons_spawn.next() {
                self.manager.random_weapon_counter = self.stage.random.between(soonest, latest);
            }
            self.manager.random_weapon_counter += self.manager.extra_spawn_weapon_time;
            let along = self.stage.random.between(0.0, WIDEST);
            let is_left = std::mem::take(&mut self.manager.spawned_last_weapon_on_left_side);
            self.manager.spawned_last_weapon_on_left_side = !is_left;
            let at = vec3(0.0, HEIGHT, if is_left { -along } else { along });
            let Some(weapon) = self.weapon_selection_handler.get_random_weapon_index(&mut self.stage.random) else {
                return;
            };
            let made = self.brawl.drop_from_the_sky(&mut self.stage, usize::from(weapon), at, Quat::IDENTITY);
            if let Some(body) = made.filter(|_| self.spawns_presents()) {
                self.change_to_present(body);
            }
            let spawned = made.map(|body| self.stage.scene.reference_to(body));
            self.brawl.spawned_weapons.extend(spawned);
            if self.stage.random.value() <= ANOTHER_ONE_ABOVE {
                return;
            }
        }
    }

    pub fn change_to_present(&mut self, body: BodyId) {
        self.stage.stop_constant_forces(body);
        self.manager.presents.insert(body);
    }

    pub fn spawns_presents(&self) -> bool {
        const SCENES_WITH_PRESENTS: std::ops::RangeInclusive<u32> = 104..=124;
        SCENES_WITH_PRESENTS.contains(&self.manager.last_map_number)
    }

    pub fn is_in_lobby(&self) -> bool {
        self.manager.last_map_number == FIRST_SCENE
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
        self.manager.players_alive.retain(|alive| *alive != player);
        let damager = self.brawl.fighters[player].controller.damager;
        if let Some(damager) = damager.filter(|damager| self.controller_handler.player(*damager).is_some()) {
            if self.crown.crown_barrer == Some(player) {
                self.crown.set_new_king(damager);
                self.brawl.fighters[damager].stats.crown_steals += 1;
            }
            self.brawl.fighters[damager].stats.kills += 1;
        } else {
            self.brawl.fighters[player].stats.suicides += 1;
        }
        let is_left = |alive: &&usize| !self.brawl.fighters[**alive].info.is_dead;
        if self.manager.players_alive.iter().filter(is_left).count() <= 1 && !self.is_network_match() {
            let now = self.brawl.fighters[player].random_at_its_death.take();
            let now = now.map(|then| std::mem::replace(&mut self.stage.random, then));
            self.all_but_one_players_died();
            self.stage.random = now.unwrap_or_else(|| self.stage.random.clone());
        }
        self.brawl.fighters[player].stats.deaths += 1;
    }

    pub(crate) fn end_of_the_round(&self) -> EndOfTheRound {
        let is_left = |alive: &&usize| !self.brawl.fighters[**alive].info.is_dead;
        let draws = [
            true,
            !self.manager.has_shown_the_win_text,
            true,
            !self.level_selection.shows_the_statistics_next() && self.map_selection_handler.has_a_map(),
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
        self.happened.push(Happening::Won { winner, text, sound });
        self.manager.last_winner = winner.or(self.manager.last_winner);
        let next = self.level_selection.get_next_level(&mut self.map_selection_handler, &mut self.stage.random);
        self.start_match(next, true);
        if let Some(winner) = winner {
            self.crown.set_new_king(winner);
        }
    }

    pub(crate) fn network_all_players_died_but_one(&mut self, next: NextLevel, winner: Option<usize>) {
        self.online_room.has_started = true;
        let winner = winner.and_then(|winner| self.controller_handler.player_with_id(winner));
        let winner = winner.map(|winner| winner.fighter);
        let text = winner.map(|winner| {
            self.crown.set_new_king(winner);
            self.manager.last_winner = Some(winner);
            let text = self.get_random_win_text();
            self.draw_for_the_animation_of_the_win_text();
            text
        });
        let sound = self.get_random_win_clip();
        self.happened.push(Happening::Won { winner, text, sound });
        for player in self.players() {
            self.set_active(player, false);
        }
        self.start_match(Some(next), true);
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

    pub fn start_match(&mut self, next: Option<NextLevel>, move_players: bool) {
        if self.manager.in_fight {
            self.brawl.on_match_ended();
        }
        if let Some(winner) = self.manager.last_winner {
            self.brawl.fighters[winner].stats.wins += 1;
        }
        self.enable_objects();
        self.manager.in_fight = false;
        if let Some([soonest, latest]) = self.options.weapons_spawn.first() {
            self.manager.random_weapon_counter = self.stage.random.between(soonest, latest);
        }
        self.manager.random_weapon_counter += self.manager.extra_spawn_weapon_time;
        if let Some(next) = next {
            self.start_map_sequence(next, move_players);
        }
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
        self.happened.extend([Happening::MapInfoHides, Happening::CountsDown]);
        self.manager.count_down.countdown();
        self.manager.routines.extend([Routine::Count, Routine::CountDown { until: self.realtime + COUNTS_FOR }]);
    }

    pub(crate) fn count(&mut self) {
        self.manager.count_down.count(&mut self.stage.random, self.realtime_seconds);
        if self.manager.count_down.is_counting() {
            self.manager.routines.push(Routine::Count);
        }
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

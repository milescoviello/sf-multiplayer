use std::collections::BTreeSet;

use sf_characters::Toss;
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
    pub(crate) moving: Vec<Moving>,
    pub(crate) dont_spawn_items: bool,
    pub(crate) extra_spawn_weapon_time: f32,
    pub random_weapon_counter: f32,
    pub presents: BTreeSet<BodyId>,
    spawned_last_weapon_on_left_side: bool,
    has_shown_the_win_text: bool,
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
            moving: vec![],
            dont_spawn_items: false,
            extra_spawn_weapon_time: 0.0,
            random_weapon_counter: NEVER_BEFORE_THE_FIRST_FIGHT,
            presents: BTreeSet::new(),
            spawned_last_weapon_on_left_side: false,
            has_shown_the_win_text: false,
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
            if self.manager.dont_spawn_items || self.options.weapons_spawn == WeaponsSpawn::Never {
                return;
            }
            if let Some([soonest, latest]) = self.options.weapons_spawn.next() {
                self.manager.random_weapon_counter = self.random.between(soonest, latest);
            }
            self.manager.random_weapon_counter += self.manager.extra_spawn_weapon_time;
            let along = self.random.between(0.0, WIDEST);
            let is_left = std::mem::take(&mut self.manager.spawned_last_weapon_on_left_side);
            self.manager.spawned_last_weapon_on_left_side = !is_left;
            let at = vec3(0.0, HEIGHT, if is_left { -along } else { along });
            let Some(weapon) = self.weapon_selection_handler.get_random_weapon_index(&mut self.random) else { return };
            let made = self.brawl.lay(&mut self.stage, usize::from(weapon), at, Quat::IDENTITY, Toss::Falls);
            if let Some(body) = made.filter(|_| self.spawns_presents()) {
                self.stage.stop_constant_forces(body);
                self.manager.presents.insert(body);
            }
            if self.random.value() <= ANOTHER_ONE_ABOVE {
                return;
            }
        }
    }

    pub fn spawns_presents(&self) -> bool {
        const SCENES_WITH_PRESENTS: std::ops::RangeInclusive<u32> = 104..=124;
        SCENES_WITH_PRESENTS.contains(&self.manager.last_map_number)
    }

    pub(crate) fn revive_player(&mut self, player: usize) {
        self.manager.players_alive.push(player);
        self.brawl.fighters[player].revive(&self.brawl.anatomy);
    }

    pub(crate) fn revive_all_players(&mut self) {
        self.manager.players_alive.clear();
        for player in self.players() {
            self.revive_player(player);
        }
    }

    pub(crate) fn players(&self) -> Vec<usize> {
        self.controller_handler.players.iter().map(|player| player.fighter).collect()
    }

    pub(crate) fn kill_player(&mut self, player: usize) {
        self.manager.players_alive.retain(|alive| *alive != player);
        let damager = self.brawl.fighters[player].damager;
        if let Some(damager) = damager.and_then(|damager| self.controller_handler.player_mut(damager)) {
            damager.stats.kills += 1;
            if self.crown.crown_barrer == Some(player) {
                damager.stats.crown_steals += 1;
                self.crown.set_new_king(damager.fighter);
            }
        } else if let Some(own) = self.controller_handler.player_mut(player) {
            own.stats.suicides += 1;
        }
        let is_left = |alive: &&usize| !self.brawl.fighters[**alive].info.is_dead;
        if self.manager.players_alive.iter().filter(is_left).count() <= 1 {
            self.all_but_one_players_died();
        }
        if let Some(own) = self.controller_handler.player_mut(player) {
            own.stats.deaths += 1;
        }
    }

    fn all_but_one_players_died(&mut self) {
        self.online_room.has_started = true;
        let winner = self.manager.players_alive.first().copied();
        let (texts, sounds) =
            self.start_scene().map_or((0, 0), |start| (start.words_for_winners.len(), start.sounds_for_winners));
        let text = self.random.range(0, texts as i32) as usize;
        self.draw_for_the_animation_of_the_win_text();
        let sound = self.random.range(0, sounds as i32) as usize;
        self.happened.push(Happening::Won { winner, text, sound });
        self.manager.last_winner = winner.or(self.manager.last_winner);
        let next = self.level_selection.get_next_level(&mut self.map_selection_handler, &mut self.random);
        self.start_match(next);
        if let Some(winner) = winner {
            self.crown.set_new_king(winner);
        }
    }

    fn draw_for_the_animation_of_the_win_text(&mut self) {
        if !std::mem::replace(&mut self.manager.has_shown_the_win_text, true) {
            self.random.value();
        }
    }

    fn start_match(&mut self, next: Option<NextLevel>) {
        let winner = self.manager.last_winner;
        if let Some(winner) = winner.and_then(|winner| self.controller_handler.player_mut(winner)) {
            winner.stats.wins += 1;
        }
        self.enable_objects();
        self.manager.in_fight = false;
        if let Some([soonest, latest]) = self.options.weapons_spawn.first() {
            self.manager.random_weapon_counter = self.random.between(soonest, latest);
        }
        self.manager.random_weapon_counter += self.manager.extra_spawn_weapon_time;
        if let Some(next) = next {
            self.start_map_sequence(next);
        }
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

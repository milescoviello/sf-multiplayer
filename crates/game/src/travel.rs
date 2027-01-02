use sf_characters::{Fighting, Limb, MAP, START, SetMovementAbility};
use sf_maps::{BuiltByHand, Call, ConstantForce, Curve, Travel, UnityRandom, evaluate};
use sf_physics::math::{Vec3, vec3};
use sf_physics::script::lerp;
use sf_stage::{AnimationTarget, CodeStateAnimation, Cue, Frame, Property};

use crate::aspect_fix::USUAL_MAP_SIZE;
use crate::elsewhere::OnScreen;
use crate::game::{Game, Happening};
use crate::map_wrapper::{MapType, MapWrapper};
use crate::multiplayer_manager::arriving;
use crate::multiplayer_manager::elsewhere::ConnectionErrorType;
use crate::time_manager::ticks_of_the_clock;

const EDGE: &str = "Death";
#[cfg(test)]
mod between_two_maps;

const ONE_ABOVE: Vec3 = vec3(0.0, 1.0, 0.0);
const LATE_COMERS_FALL_FROM: Vec3 = vec3(0.0, 12.0, 0.0);
const THE_DEAD_WAIT_AT: Vec3 = vec3(0.0, -100.0, 0.0);

#[derive(Clone, Copy)]
pub struct Holder {
    pub position: Vec3,
}

impl AnimationTarget for Holder {
    fn has_rect_transform(&self) -> bool {
        false
    }

    fn get(&self, _: Property) -> Vec3 {
        self.position
    }

    fn set(&mut self, _: Property, to: Vec3) {
        self.position = to;
    }

    fn set_active(&mut self, _: bool) {}

    fn invoke(&mut self, _: &[Call]) {}
}

#[derive(Clone)]
pub struct Maps {
    pub animation: CodeStateAnimation,
    pub(crate) holder: Holder,
    global_position: Vec3,
    following: Vec<u64>,
    move_player_curve: Curve,
    move_player_time: f32,
    asked_for: Option<MapWrapper>,
    old: Option<u64>,
    has_come: bool,
    blown_away: Vec<usize>,
}

impl Maps {
    pub fn new(travel: &Travel) -> Self {
        let mut holder = Holder { position: Vec3::from_array(travel.starts_at) };
        Self {
            animation: CodeStateAnimation::start(&travel.map, &mut holder),
            global_position: holder.position,
            holder,
            following: vec![],
            move_player_curve: travel.players.clone(),
            move_player_time: travel.players_seconds,
            asked_for: None,
            old: None,
            has_come: true,
            blown_away: vec![],
        }
    }
}

#[derive(Clone, Debug)]
pub enum Routine {
    StartMapSequence { next: MapWrapper, move_players: bool, began: u64, at: Sequence },
    LoadMap { at: Loading },
    RemoveMap { map: u64, until: f64 },
    PrepareMapForTravel { until: f64 },
    HideMapInfo { until: f64 },
    ShowTheErrorText { until: f64 },
    InitSyncedObjects { until: f64 },
    StartCountdownAfterSeconds { timer: f32 },
    CountDown { until: f64 },
    Count,
}

#[derive(Clone, Copy, Debug)]
pub enum Sequence {
    SlowsDown,
    IsLoading,
    HasLoaded,
    Waits { until: f64 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Loading {
    Waits,
    IsThere,
}

#[derive(Clone, Copy, Debug)]
pub struct Moving {
    pub player: usize,
    target_position: Vec3,
    movement_direction: Vec3,
    t: f32,
    is_new: bool,
}

impl Moving {
    pub(crate) fn begin(player: usize, target_position: Vec3, movement_direction: Vec3) -> Self {
        Self { player, target_position, movement_direction, t: 0.0, is_new: true }
    }
}

impl Game {
    pub(crate) fn move_the_maps(&mut self) {
        let Maps { following, global_position, .. } = &self.manager.maps;
        for map in following {
            if let Some(level) = self.brawl.levels.get_mut(map) {
                level.slides_to = Some(*global_position);
            }
        }
    }

    fn map_before_this_one(&self) -> Option<u64> {
        self.manager.maps.old.or(self.manager.still_in_menu.then_some(START))
    }

    pub fn map_that_leaves(&self) -> Option<u64> {
        let slides_away = self.manager.routines.iter().find_map(|routine| match routine {
            Routine::RemoveMap { map, .. } => Some(*map),
            _ => None,
        });
        slides_away.or_else(|| self.map_before_this_one())
    }

    pub fn current_map_info(&self) -> Option<u64> {
        if self.manager.is_loading { self.map_before_this_one() } else { Some(MAP) }
    }

    pub(crate) fn update_the_maps(&mut self, seconds: f32) {
        let frame = Frame { seconds, unscaled_seconds: self.unscaled_seconds, pause_time: self.time.pause_time };
        let maps = &mut self.manager.maps;
        maps.global_position = maps.holder.position;
        maps.animation.update(frame, &mut maps.holder);
    }

    /// The engine goes on with coroutines after all updates: whoever leaves the room still follows the buttons once more.
    pub(crate) fn go_on_with_the_routines(&mut self) {
        let started_in_this_frame = self.manager.routines.split_off(self.manager.routines_to_resume);
        for routine in std::mem::take(&mut self.manager.routines) {
            match routine {
                Routine::StartMapSequence { next, move_players, began, at } => {
                    self.go_on_with_the_sequence(next, move_players, began, at);
                }
                Routine::LoadMap { at } => self.load_map(at),
                Routine::RemoveMap { map, until } => self.remove_map(map, until),
                Routine::PrepareMapForTravel { until } => self.let_the_map_go(until),
                Routine::HideMapInfo { until } => self.hide_the_map_info(until),
                Routine::ShowTheErrorText { until } => self.show_the_error_text(until),
                Routine::InitSyncedObjects { until } => self.let_the_players_go(until),
                Routine::StartCountdownAfterSeconds { timer } => self.start_countdown_after_seconds(timer),
                Routine::CountDown { until } => self.count_down(until),
                Routine::Count => self.count(),
            }
        }
        self.manager.routines.extend(started_in_this_frame);
    }

    pub(crate) fn end_the_frame_of_the_maps(&mut self, seconds: f32) {
        const REMOVED_AFTER_SECONDS: f32 = 5.0;
        let frame = Frame { seconds, unscaled_seconds: self.unscaled_seconds, pause_time: self.time.pause_time };
        let maps = &mut self.manager.maps;
        maps.animation.end_of_frame(frame, &mut maps.holder);
        let blown_away = std::mem::take(&mut maps.blown_away);
        if let Some(scene) = self.brawl.levels.get_mut(&START) {
            for node in blown_away {
                scene.remove_after(node, REMOVED_AFTER_SECONDS);
            }
        }
    }

    pub(crate) fn is_waiting(&self, until: f64) -> bool {
        const LESS_THAN_A_FRAME: f64 = 1e-4;
        self.realtime + LESS_THAN_A_FRAME < until
    }

    /// The game would load both maps when a host changes the map twice in a row, and each player could see another one.
    pub(crate) fn stop_the_travel_underway(&mut self) {
        self.manager
            .routines
            .retain(|routine| matches!(routine, Routine::RemoveMap { .. } | Routine::ShowTheErrorText { .. }));
        self.manager.moving.clear();
        self.manager.maps.asked_for = None;
        self.manager.is_loading = false;
        self.stop_the_countdown();
    }

    pub(crate) fn start_map_sequence(&mut self, next: MapWrapper, move_players: bool) {
        let began = self.stage.next_in_the_order_of_updates();
        self.go_on_with_the_sequence(next, move_players, began, Sequence::SlowsDown);
    }

    /// The engine goes on with coroutines in the order in which they began, and a weapon that a hand puts in its place once
    /// everything is held is rounded in another way than before that.
    pub(crate) fn when_the_map_sequence_began(&self) -> Option<u64> {
        self.manager.routines.iter().find_map(|routine| match routine {
            Routine::StartMapSequence { began, .. } => Some(*began),
            _ => None,
        })
    }

    fn go_on_with_the_sequence(&mut self, next: MapWrapper, move_players: bool, began: u64, at: Sequence) {
        const SLOWEST: f32 = 0.01;
        const SLOWS_PER_SECOND: f32 = 3.0;
        const NEW_MAP_COMES_AFTER: f64 = 1.1;
        let at = match at {
            Sequence::SlowsDown if self.time.manager_time > SLOWEST => {
                self.time.manager_time = lerp(self.time.manager_time, 0.0, self.unscaled_seconds * SLOWS_PER_SECOND);
                Sequence::SlowsDown
            }
            Sequence::SlowsDown => {
                self.leave_the_map();
                self.manager.is_loading = true;
                if !self.level_selection.is_downloading_maps() && !self.level_selection.last_map_needed_downloading() {
                    self.load_map_courotine(&next);
                }
                Sequence::IsLoading
            }
            Sequence::IsLoading if self.manager.is_loading => Sequence::IsLoading,
            Sequence::IsLoading => Sequence::HasLoaded,
            Sequence::HasLoaded => {
                if self.is_network_match() {
                    self.multiplayer_manager.check_for_ground_weapons();
                    arriving::update_ui(self);
                }
                self.happened.push(Happening::OldMapLeaves);
                self.send_the_players_to_the_map(&next, move_players);
                self.remove_the_old_map();
                self.happened.push(Happening::MapInfoChanges { map: next.clone() });
                Sequence::Waits { until: self.realtime + NEW_MAP_COMES_AFTER }
            }
            Sequence::Waits { until } if self.is_waiting(until) => at,
            Sequence::Waits { .. } => return self.let_the_map_come(next),
        };
        self.manager.routines.push(Routine::StartMapSequence { next, move_players, began, at });
    }

    pub fn load_map_courotine(&mut self, map: &MapWrapper) {
        let Some(found) = map.find(&self.files.pack) else {
            let error = ConnectionErrorType::DownloadFailure;
            self.show(OnScreen::LoadsThenFails { error, extra: String::new() });
            return;
        };
        let size = found.map_size.unwrap_or(USUAL_MAP_SIZE);
        self.manager.maps.asked_for = Some(map.clone());
        if map.map_type != MapType::Landfall as u8 {
            if found.built_by_hand.as_ref().is_some_and(|built| built.seeds_from_the_clock) {
                self.stage.random = UnityRandom::new(self.ticks_now() as i32);
            }
            self.load_the_scene_asked_for();
        }
        self.on_map_size_changed(size);
        self.manager.routines.push(Routine::LoadMap { at: Loading::Waits });
    }

    fn ticks_now(&self) -> i64 {
        self.stopped_clock.unwrap_or_else(ticks_of_the_clock)
    }

    pub fn on_map_size_changed(&mut self, new_size: f32) {
        let scale = new_size / USUAL_MAP_SIZE;
        self.camera.set_map_size(new_size);
        if let Some(scene) = self.brawl.levels.get_mut(&START)
            && let Some(edge) = scene.tree.nodes.iter().position(|node| node.name == EDGE && node.parent.is_none())
        {
            scene.act_at(&mut self.stage, edge, 0.0, |edge| edge.set_scale(edge.node, vec3(1.0, scale, scale)));
        }
        self.happened.push(Happening::MapSizeChanges { scale });
        self.manager.last_applied_scale = scale;
    }

    fn leave_the_map(&mut self) {
        self.brawl.steam_stats.clean_up_and_store_stats();
        let is_in_a_scene_of_its_own = self.manager.last_map_number.map_type == MapType::Landfall as u8;
        if let Some(map) = self.brawl.levels.get_mut(&MAP).filter(|_| is_in_a_scene_of_its_own) {
            map.hold_everything(&mut self.stage);
        }
        self.stage.scene.hold_the_bodies_elsewhere();
        for player in self.players() {
            self.brawl.fighters[player].controller.on_unload_map();
            self.brawl.fighters[player].hold(&self.brawl.anatomy, &mut self.stage, true);
        }
        self.time.manager_time = 1.0;
        self.brawl.shrink_what_goes_with_the_level(&mut self.stage);
        self.happened.push(Happening::WhatGoesWithTheLevelShrinks);
        let Some(start) = &self.files.pack.start else { return };
        if let Some(scene) = self.brawl.levels.get_mut(&START) {
            for node in &start.under_the_manager {
                scene.switch_colliders(&mut self.stage, *node as usize, false);
            }
        }
    }

    pub(crate) fn load_the_scene_asked_for(&mut self) {
        let Some(next) = self.manager.maps.asked_for.take() else { return };
        self.stage.side = self.side();
        let mut set_aside = None;
        if std::mem::replace(&mut self.manager.maps.has_come, false) {
            set_aside = self.brawl.set_the_map_aside();
            self.manager.maps.old = set_aside;
        } else {
            self.brawl.unload(&mut self.stage, MAP);
        }
        if let Some(old) = self.manager.maps.old {
            self.manager.maps.following.iter_mut().filter(|map| **map == MAP).for_each(|map| *map = old);
        }
        let files = self.files.clone();
        if let Some(map) = next.find(&files.pack) {
            self.brawl.load(&mut self.stage, &map.tree);
            self.size_what_was_built_by_hand(map.built_by_hand.as_ref());
            self.happened.push(Happening::MapIsThere { scene: map.scene });
            self.note_what_the_map_shares();
            self.meet_the_objects_of_the_map();
            self.note_the_stat_level(&next, set_aside);
        }
    }

    pub(crate) fn size_what_was_built_by_hand(&mut self, built: Option<&BuiltByHand>) {
        const ROOT: usize = 0;
        let (Some(built), Some(level)) = (built, self.brawl.levels.get_mut(&MAP)) else { return };
        level.act_at(&mut self.stage, ROOT, 0.0, |own| {
            for (node, size) in &built.sizes_after_it_was_made {
                own.set_scale(*node as usize, Vec3::from_array(*size));
            }
            own.set_position(ROOT, Vec3::from_array(built.moves_to));
            built.goes_at_once.iter().for_each(|node| own.destroy(*node as usize));
        });
    }

    fn load_map(&mut self, at: Loading) {
        if at == Loading::Waits {
            self.manager.routines.push(Routine::LoadMap { at: Loading::IsThere });
            return;
        }
        self.manager.is_loading = false;
        let share_of_a_step = self.clock.share_of_a_step();
        if let Some(map) = self.brawl.levels.get_mut(&MAP) {
            map.cues.push(Cue::Hide { share_of_a_step });
        }
    }

    fn send_the_players_to_the_map(&mut self, next: &MapWrapper, move_players: bool) {
        let files = self.files.clone();
        let Some(map) = next.find(&files.pack) else { return };
        self.manager.dont_spawn_items = map.no_weapon_drops;
        self.hoard_handler.can_spawn_bots = map.can_spawn_bots();
        self.manager.extra_spawn_weapon_time = map.extra_weapon_delay;
        for (place, player) in self.controller_handler.players.clone().into_iter().enumerate() {
            let fighter = &self.brawl.fighters[player.fighter];
            let is_seat = self.network_players.contains_key(&player.fighter);
            let target_position = if is_seat && fighter.controller.has_control && !move_players {
                if fighter.health_handler.first_death_flag { THE_DEAD_WAIT_AT } else { LATE_COMERS_FALL_FROM }
            } else {
                let given = self.multiplayer_manager.places.get(&player.player_id).copied();
                let place = if is_seat { given.unwrap_or(player.player_id) } else { place };
                let point = map.spawn_points.get(place).or(map.spawn_points.first());
                point.copied().map_or(Vec3::ZERO, Vec3::from_array)
            };
            self.move_player(player.fighter, target_position);
        }
    }

    fn remove_the_old_map(&mut self) {
        const UNLOADED_AFTER: f64 = 1.0;
        if std::mem::take(&mut self.manager.still_in_menu) {
            self.blow_the_room_away();
            return;
        }
        let Some(old) = self.manager.maps.old.take() else { return };
        self.manager.maps.animation.state1 = true;
        if let Some(level) = self.brawl.levels.get_mut(&old) {
            level.cues.push(Cue::SlideIn);
        }
        self.manager.routines.push(Routine::RemoveMap { map: old, until: self.realtime + UNLOADED_AFTER });
    }

    fn blow_the_room_away(&mut self) {
        const FORCE: [f32; 3] = [0.0, 0.0, 1_000_000.0];
        let Some(start) = &self.files.pack.start else { return };
        let Some(scene) = self.brawl.levels.get_mut(&START) else { return };
        let blown = start.under_the_manager.iter().flat_map(|top| scene.nodes_under(*top as usize));
        for node in blown.collect::<Vec<_>>() {
            let Some(body) = scene.added.bodies[node] else { continue };
            let nothing = [0.0; 3];
            let force =
                ConstantForce { force: FORCE, relative_force: nothing, torque: nothing, relative_torque: nothing };
            self.stage.add_constant_force(body, force);
            self.manager.maps.blown_away.push(node);
        }
        scene.destroy(start.room as usize);
    }

    fn remove_map(&mut self, map: u64, until: f64) {
        if self.is_waiting(until) {
            self.manager.routines.push(Routine::RemoveMap { map, until });
            return;
        }
        self.manager.maps.following.retain(|following| *following != map);
        self.brawl.unload(&mut self.stage, map);
    }

    fn let_the_map_come(&mut self, next: MapWrapper) {
        const TIED_FOR: f64 = 1.0;
        self.manager.maps.animation.state1 = false;
        self.manager.maps.has_come = true;
        self.manager.maps.following.push(MAP);
        if let Some(map) = self.brawl.levels.get_mut(&MAP) {
            map.cues.push(Cue::SlideIn);
        }
        self.manager.routines.push(Routine::PrepareMapForTravel { until: self.realtime + TIED_FOR });
        self.manager.last_map_number = next;
        self.happened.push(Happening::MapComes);
    }

    fn let_the_map_go(&mut self, until: f64) {
        const SYNCED_AFTER: f64 = 0.5;
        const SHOWS_THE_MAP_INFO_FOR: f64 = 1.0;
        if self.is_waiting(until) || self.manager.maps.animation.is_animating() {
            self.manager.routines.push(Routine::PrepareMapForTravel { until });
            return;
        }
        if let Some(map) = self.brawl.levels.get_mut(&MAP) {
            map.cues.push(Cue::LetGo);
        }
        if self.is_network_match() {
            self.multiplayer_manager.packet_handler.statistics.start_recording();
            self.time.manager_time = 0.0;
            self.happened.push(Happening::ReadyUp);
            self.multiplayer_manager.ready_up();
            self.manager.routines.push(Routine::InitSyncedObjects { until: self.realtime + SYNCED_AFTER });
        } else {
            self.manager.routines.push(Routine::HideMapInfo { until: self.realtime + SHOWS_THE_MAP_INFO_FOR });
        }
    }

    /// The text of the loading screen takes one random number when it is on for the first time.
    fn show_the_error_text(&mut self, until: f64) {
        if self.is_waiting(until) {
            self.manager.routines.push(Routine::ShowTheErrorText { until });
        } else if !std::mem::replace(&mut self.manager.error_text_is_awake, true) {
            self.stage.random.between(0.0, 1.0);
        }
    }

    fn hide_the_map_info(&mut self, until: f64) {
        if self.is_waiting(until) {
            self.manager.routines.push(Routine::HideMapInfo { until });
        } else {
            self.happened.push(Happening::MapInfoHides);
        }
    }

    fn let_the_players_go(&mut self, until: f64) {
        if self.is_waiting(until) {
            self.manager.routines.push(Routine::InitSyncedObjects { until });
            return;
        }
        arriving::init_synced_objects(self);
        self.start_countdown_after_seconds(0.0);
        for player in self.players() {
            self.brawl.fighters[player].hold(&self.brawl.anatomy, &mut self.stage, false);
        }
    }

    fn move_player(&mut self, player: usize, target_position: Vec3) {
        self.brawl.fighters[player].hold(&self.brawl.anatomy, &mut self.stage, true);
        self.disarm_players();
        self.brawl.fighters[player].set_collision(&mut self.stage, false);
        let movement_direction = target_position + ONE_ABOVE - self.hip(player);
        self.manager.moving.push(Moving::begin(player, target_position, movement_direction));
    }

    fn disarm_players(&mut self) {
        for player in self.players() {
            Fighting::dissarm(&mut self.brawl.fighters[player], &mut self.stage);
            self.brawl.fighters[player].thaw();
        }
    }

    /// The engine goes on with coroutines after all updates, so the wings of a boss beat once more in the frame that takes
    /// them off. The oldest go first: who flies already is moved before a hand reaches for a weapon.
    pub(crate) fn move_the_players(&mut self, seconds: f32, have_just_started: bool) {
        let moving: Vec<Moving> =
            self.manager.moving.extract_if(.., |moving| moving.is_new == have_just_started).collect();
        self.note_the_places_before_the_flight(&moving);
        for mut moving in moving {
            if std::mem::take(&mut moving.is_new) {
                SetMovementAbility::reset(&mut self.brawl.fighters[moving.player]);
            }
            self.go_on_moving(moving, seconds);
        }
    }

    fn go_on_moving(&mut self, mut moving: Moving, seconds: f32) {
        let Maps { move_player_curve, move_player_time, animation, .. } = &self.manager.maps;
        let Moving { player, target_position, movement_direction, t, .. } = moving;
        if t < *move_player_time {
            moving.t = t + seconds;
            let at = |t: f32| evaluate(move_player_curve, t / *move_player_time);
            let delta_position = at(moving.t) - at(t);
            self.brawl.fighters[player].carry_by(
                &self.brawl.anatomy,
                &mut self.stage,
                movement_direction * delta_position,
            );
        } else if animation.is_animating() {
            let remaining_distance = target_position + ONE_ABOVE - self.hip(player);
            self.brawl.fighters[player].carry_by(&self.brawl.anatomy, &mut self.stage, remaining_distance);
        } else {
            if !self.is_network_match() {
                self.brawl.fighters[player].hold(&self.brawl.anatomy, &mut self.stage, false);
            }
            self.brawl.fighters[player].set_collision(&mut self.stage, true);
            self.revive_all_players();
            self.manager.in_fight |= !self.is_network_match();
            return;
        }
        self.manager.moving.push(moving);
    }

    fn hip(&self, player: usize) -> Vec3 {
        let hip = self.brawl.fighters[player].bodies[Limb::Hip as usize];
        self.stage.scene.bodies[hip].pose().position
    }
}

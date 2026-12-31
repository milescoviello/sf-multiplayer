use std::collections::BTreeSet;

use sf_characters::MAP;
use sf_physics::BodyId;
use sf_stage::Side;

use crate::callback::Thrown;
use crate::game::Game;
use crate::map_info_syncable_base;
use crate::multiplayer_manager::Shared;
use crate::network_player;
use crate::network_syncable_object;
use crate::network_syncable_object::things::Things;
use crate::p2p_package_handler;
use crate::syncable_object_manager;

impl Game {
    pub(crate) fn is_inside_lobby(&self) -> bool {
        self.multiplayer_manager.matchmaking_handler.is_inside_lobby()
    }

    pub(crate) fn side(&self) -> Side {
        match (self.is_network_match(), self.multiplayer_manager.is_server()) {
            (false, _) => Side::Alone,
            (true, true) => Side::Host,
            (true, false) => Side::Guest,
        }
    }

    pub(super) fn note(&mut self, result: Result<(), Thrown>) {
        self.thrown.extend(result.err());
    }

    /// The engine starts what a frame made before the first step of the next one.
    pub(crate) fn start_what_was_made(&mut self) {
        if !self.is_inside_lobby() {
            return;
        }
        let waiting = self.network_players.iter().filter(|(_, own)| !own.has_started).map(|(player, _)| *player);
        for player in waiting.collect::<Vec<_>>() {
            network_player::start(self, player);
        }
        self.start_the_chat_managers();
        for object in self.active_synced_objects() {
            if !std::mem::replace(&mut self.syncable(object).has_started, true) {
                network_syncable_object::start(self, object);
            }
        }
    }

    fn active_synced_objects(&self) -> Vec<Shared> {
        self.syncables.keys().copied().filter(|object| self.is_active_and_enabled(*object)).collect()
    }

    pub(crate) fn listen_to_the_others(&mut self) {
        self.stage.side = self.side();
        self.multiplayer_manager.update_index_handler.update();
        self.multiplayer_manager.packet_handler.unscaled_time = self.realtime as f32;
        let heard = p2p_package_handler::update(self);
        self.note(heard);
    }

    pub(crate) fn update_a_network_player(&mut self, player: usize) {
        if self.is_inside_lobby() && self.network_players.get(&player).is_some_and(|own| own.has_started) {
            let heard = network_player::update(self, player, self.unscaled_seconds);
            self.note(heard);
        }
    }

    pub(crate) fn fixed_update_the_network_players(&mut self) {
        let (time, delta_time) = (self.clock.fixed_time as f32, self.stage.scene.settings.step_seconds);
        for player in self.network_players.keys().copied().collect::<Vec<_>>() {
            network_player::fixed_update(self, player, time, delta_time);
        }
        self.multiplayer_manager.update_index_handler.fixed_update();
    }

    pub(crate) fn update_the_synced_objects(&mut self, seconds: f32) {
        let mut platforms = std::mem::take(&mut self.map_info_syncables);
        for own in &mut platforms {
            if self.is_active_and_enabled(Shared::Part(own.node)) {
                map_info_syncable_base::update(self, own, self.unscaled_seconds);
            }
        }
        self.map_info_syncables = platforms;
        for object in self.active_synced_objects() {
            network_syncable_object::update(self, object, seconds);
        }
    }

    pub(crate) fn late_update_the_synced_objects(&mut self) {
        if self.is_inside_lobby() {
            let heard = syncable_object_manager::late_update(self, self.clock.time as f32);
            self.note(heard);
        }
        for object in self.active_synced_objects() {
            network_syncable_object::late_update(self, object, self.unscaled_seconds);
        }
        self.destroy_the_doomed();
        self.forget_what_is_gone();
    }

    pub(crate) fn meet_the_objects_of_the_map(&mut self) {
        self.syncables.retain(|object, _| !matches!(object, Shared::Part(_)));
        self.map_info_syncables.clear();
        let Some(map) = self.brawl.levels.get(&MAP).filter(|_| self.is_inside_lobby()) else { return };
        let rate = |(node, start_pos): (usize, [f32; 2])| Some((node, map.sends_per_second(node)?, start_pos));
        let platforms: Vec<_> = map.start_places_of_the_platforms().into_iter().filter_map(rate).collect();
        let (infos, synced_nodes) = (map.map_infos_of_the_animations(), map.synced_nodes());
        for (node, send_rate_per_second, start_pos) in platforms {
            let own = map_info_syncable_base::awake(self, node, send_rate_per_second, start_pos);
            self.map_info_syncables.push(own);
        }
        for object in synced_nodes {
            self.meet_a_synced_object(Shared::Part(object));
        }
        if self.side() == Side::Host {
            for info in &infos {
                self.multiplayer_manager.send_map_info(info);
            }
        }
    }

    /// The engine destroys objects at the end of the frame, so until then a second message still finds them.
    fn destroy_the_doomed(&mut self) {
        for object in std::mem::take(&mut self.doomed) {
            let body = self.body_of(object);
            match object {
                Shared::Default | Shared::Destroyed => {}
                Shared::Loose(body) => self.brawl.remove_weapon(&mut self.stage, body),
                Shared::Level(level, 0) => self.brawl.unload(&mut self.stage, level),
                Shared::Level(level, node) => {
                    self.brawl.levels.get_mut(&level).into_iter().for_each(|level| level.destroy(node));
                }
                Shared::Device(device) => self.brawl.unmake(&mut self.stage, device),
                Shared::Part(node) => match body.filter(|body| self.brawl.is_a_weapon_to_pick_up(*body)) {
                    Some(weapon) => self.brawl.remove_weapon(&mut self.stage, weapon),
                    None => self.brawl.levels.get_mut(&MAP).into_iter().for_each(|map| map.destroy(node)),
                },
            }
        }
        for object in std::mem::take(&mut self.stops_syncing) {
            self.syncables.remove(&object);
            let synced = self.multiplayer_manager.spawned_syncable_objects.values_mut();
            synced.filter(|own| **own == object).for_each(|own| *own = Shared::Destroyed);
        }
    }

    fn body_of(&self, object: Shared) -> Option<BodyId> {
        self.level_with(object).and_then(|(level, node)| level.added.bodies[node])
    }

    fn forget_what_is_gone(&mut self) {
        let manager = &self.multiplayer_manager;
        let numbered = manager.spawned_weapons.iter().chain(manager.spawned_syncable_objects.iter());
        let known: BTreeSet<Shared> = numbered.map(|(_, own)| own).chain(self.syncables.keys().copied()).collect();
        let is_gone = |own: &Shared| own.is_there() && !self.is_still_there(*own);
        let gone: BTreeSet<Shared> = known.into_iter().filter(is_gone).collect();
        if gone.is_empty() {
            return;
        }
        let manager = &mut self.multiplayer_manager;
        let numbered = manager.spawned_weapons.values_mut().chain(manager.spawned_syncable_objects.values_mut());
        numbered.filter(|own| gone.contains(own)).for_each(|own| *own = Shared::Destroyed);
        self.syncables.retain(|own, _| !gone.contains(own));
        self.weapon_spawn_ids.retain(|own, _| !gone.contains(own));
        self.all_rigid_bodies.retain(|own, _| !gone.contains(own));
        let here: BTreeSet<BodyId> = self.all_rigid_bodies.values().flatten().copied().collect();
        self.rigid_body_indexes.retain(|body, _| here.contains(body));
    }
}

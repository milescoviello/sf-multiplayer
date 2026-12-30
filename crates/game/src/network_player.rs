use sf_characters::{HealthHandler, Limb, PushKind, Report};
use sf_physics::math::{Vec3, vec3};
use sf_physics::script::lerp;

use crate::callback::Thrown;
use crate::controller_handler::Controller;
use crate::game::Game;
use crate::multiplayer_manager::elsewhere::Elsewhere;

pub mod body;
pub mod listening;
pub mod packages;
pub mod sending;

const SEND_RATE_PER_SECOND: f32 = 50.0;

#[derive(Clone, Debug, PartialEq)]
pub struct NetworkPlayer {
    pub network_spawn_id: u16,
    pub update_channel: u8,
    pub event_channel: u8,
    pub has_local_control: bool,
    pub is_active: bool,
    pub is_lerping: bool,
    pub start_pos: Vec3,
    pub end_pos: Vec3,
    pub last_package_position: Vec3,
    pub current_send_tick_count: f32,
    current_send_death_tick_count: f32,
    has_started: bool,
    has_recieved_first_package: bool,
    dont_sync_for_frames: i32,
    position: Vec3,
}

impl NetworkPlayer {
    pub fn new(position: Vec3) -> Self {
        Self {
            network_spawn_id: u16::MAX,
            update_channel: u8::MAX,
            event_channel: u8::MAX,
            has_local_control: false,
            is_active: false,
            is_lerping: false,
            start_pos: Vec3::ZERO,
            end_pos: position,
            last_package_position: Vec3::ZERO,
            current_send_tick_count: 0.0,
            current_send_death_tick_count: 0.0,
            has_started: false,
            has_recieved_first_package: false,
            dont_sync_for_frames: 0,
            position,
        }
    }

    pub fn init_network_spawn_id(&mut self, network_spawn_id: u16) {
        self.network_spawn_id = network_spawn_id;
        self.update_channel = network_spawn_id.wrapping_mul(2).wrapping_add(2) as u8;
        self.event_channel = self.update_channel.wrapping_add(1);
    }

    pub fn network_spawn_id(&self) -> Option<u16> {
        Some(self.network_spawn_id).filter(|own| *own != u16::MAX)
    }

    pub fn delay_syncing_by(&mut self, frames: i32) {
        self.dont_sync_for_frames = frames;
    }

    /// The game never notes when it starts to lerp, so one package moves a player for a single step.
    fn lerp_local_dummy(&mut self, place: Vec3, time: f32, delta_time: f32) -> Option<Vec3> {
        const LERPS_PER_SECOND: f32 = 10.0;
        const TIME_STARTED_LERPING: f32 = 0.0;
        const TIME_TAKEN_DURING_LERP: f32 = 1.0 / SEND_RATE_PER_SECOND;
        let waits = self.dont_sync_for_frames > 0;
        self.dont_sync_for_frames -= i32::from(waits);
        self.is_lerping = (time - TIME_STARTED_LERPING) / TIME_TAKEN_DURING_LERP < 1.0;
        let (from, to, share) = (place, self.end_pos, delta_time * LERPS_PER_SECOND);
        (!waits).then(|| vec3(lerp(from.x, to.x, share), lerp(from.y, to.y, share), lerp(from.z, to.z, share)))
    }
}

pub fn start(game: &mut impl Elsewhere, player: usize) {
    if !game.manager().matchmaking_handler.is_inside_lobby() {
        game.destroy_network_player(player);
        return;
    }
    if !game.network_player(player).has_local_control {
        hold_the_limbs(game, player, true);
    }
    let place = game.place_of(player);
    let own = game.network_player(player);
    (own.has_started, own.last_package_position) = (true, place);
}

fn hold_the_limbs(game: &mut impl Elsewhere, player: usize, are_held: bool) {
    for limb in 0..game.places_of_the_limbs(player).len() {
        game.set_is_kinematic(player, limb, are_held);
    }
}

pub fn update(game: &mut impl Elsewhere, player: usize, unscaled_delta_time: f32) -> Result<(), Thrown> {
    let is_dead = game.is_dead(player);
    let own = game.network_player(player);
    let (is_active, has_local_control) = (own.is_active && !is_dead, own.has_local_control);
    let (update_channel, event_channel) = (own.update_channel, own.event_channel);
    match (is_active, has_local_control) {
        (true, true) => sending::tick_sync_pos(game, player, unscaled_delta_time)?,
        (true, false) => listening::listen_for_position_packages(game, player, update_channel)?,
        (false, true) => sending::tick_sync_death(game, player, unscaled_delta_time)?,
        (false, false) => listening::listen_for_dead_packages(game, player, event_channel)?,
    }
    if is_active {
        listening::listen_for_event_packages(game, player, event_channel)
    } else {
        listening::listen_for_chat_messages(game, player, event_channel)
    }
}

pub fn fixed_update(game: &mut impl Elsewhere, player: usize, time: f32, delta_time: f32) {
    if game.network_player(player).is_lerping {
        lerp_local_dummy(game, player, time, delta_time);
    }
}

pub fn lerp_local_dummy(game: &mut impl Elsewhere, player: usize, time: f32, delta_time: f32) {
    let place = game.place_of(player);
    if let Some(place) = game.network_player(player).lerp_local_dummy(place, time, delta_time) {
        game.move_to(player, place);
    }
}

pub fn flush_channels(game: &mut impl Elsewhere, player: usize) {
    let own = game.network_player(player);
    for channel in [own.update_channel, own.event_channel] {
        game.manager().flush_channel(channel);
    }
}

pub fn take_local_control(game: &mut impl Elsewhere, player: usize) {
    game.network_player(player).has_local_control = true;
    game.enable_chat(player, true);
    if let Some(before) = game.manager().local_chat_manager.replace(player) {
        game.enable_chat(before, false);
    }
    game.enable_chat(player, true);
    if game.network_player(player).has_started {
        hold_the_limbs(game, player, false);
    }
}

pub fn set_active(game: &mut impl Elsewhere, player: usize, is_active: bool) {
    game.network_player(player).is_active = is_active;
    if !is_active {
        game.set_new_movement_type(player, 0);
        game.set_fight_state(player, 0);
    }
}

impl Game {
    pub fn listens(&self, player: &Controller) -> bool {
        let is_dead = self.brawl.fighters[player.fighter].info.is_dead;
        !is_dead && player.network.as_ref().is_some_and(|own| own.is_active)
    }

    pub fn sync_client_state(&mut self, player_id: usize, place: Vec3, report: Report) {
        let Some(player) = self.controller_handler.player_with_id(player_id) else { return };
        if !self.listens(player) {
            return;
        }
        let fighter = &mut self.brawl.fighters[player.fighter];
        let Some(own) = self.controller_handler.network_player_mut(player_id) else { return };
        if !std::mem::replace(&mut own.has_recieved_first_package, true) {
            fighter.hold(&self.brawl.anatomy, &mut self.stage, false);
        }
        own.is_lerping = true;
        own.end_pos = own.position + (place - fighter.rig_average(&self.stage.scene));
        fighter.hear(report);
    }

    pub fn sync_client_health(&mut self, player_id: usize, damage: f32, attacker: usize) {
        let Some(player) = self.controller_handler.player_with_id(player_id) else { return };
        if self.listens(player) {
            let target = player.fighter;
            let attacker = self.controller_handler.player_with_id(attacker).map(|attacker| attacker.fighter);
            HealthHandler::take_damage_from_network(&mut self.brawl, &mut self.stage, target, damage, attacker);
        }
    }

    pub fn sync_client_force_added(&mut self, player_id: usize, limb: Limb, force: Vec3, kind: PushKind) {
        let Some(player) = self.controller_handler.player_with_id(player_id) else { return };
        if !self.listens(player) {
            return;
        }
        self.brawl.fighters[player.fighter].push(&mut self.stage.scene, limb, force, kind);
        if let Some(own) = self.controller_handler.network_player_mut(player_id) {
            own.dont_sync_for_frames = 1;
        }
    }

    pub(crate) fn lerp_the_dummies(&mut self) {
        let (time, delta_time) = (self.clock.fixed_time as f32, self.stage.scene.settings.step_seconds);
        for player in &mut self.controller_handler.players {
            let Some(own) = player.network.as_mut().filter(|own| own.is_lerping) else { continue };
            let before = own.position;
            own.position = own.lerp_local_dummy(before, time, delta_time).unwrap_or(before);
            let by = own.position - before;
            if by != Vec3::ZERO {
                self.brawl.fighters[player.fighter].shift(&mut self.stage.scene, by);
            }
        }
    }

    pub(crate) fn set_active(&mut self, fighter: usize, is_active: bool) {
        let player = self.controller_handler.player_mut(fighter);
        let Some(own) = player.and_then(|player| player.network.as_mut()) else { return };
        own.is_active = is_active;
        if !is_active {
            self.brawl.fighters[fighter].stop_acting();
        }
    }
}

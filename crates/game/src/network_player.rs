use sf_characters::{HealthHandler, Limb, PushKind, Report};
use sf_physics::math::Vec3;

use crate::controller_handler::Controller;
use crate::game::Game;

const SEND_RATE_PER_SECOND: f32 = 50.0;

#[derive(Clone, Debug, PartialEq)]
pub struct NetworkPlayer {
    pub is_active: bool,
    dont_sync_for_frames: u32,
    has_recieved_first_package: bool,
    is_lerping: bool,
    time_taken_during_lerp: f32,
    position: Vec3,
    end_pos: Vec3,
}

impl NetworkPlayer {
    pub(crate) fn new(position: Vec3) -> Self {
        Self {
            is_active: false,
            dont_sync_for_frames: 0,
            has_recieved_first_package: false,
            is_lerping: false,
            time_taken_during_lerp: 1.0 / SEND_RATE_PER_SECOND,
            position,
            end_pos: position,
        }
    }

    /// The game never notes when it starts to lerp, so one package moves a player for a single step.
    fn lerp_local_dummy(&mut self, time: f32, delta_time: f32) -> Vec3 {
        const LERPS_PER_SECOND: f32 = 10.0;
        const TIME_STARTED_LERPING: f32 = 0.0;
        let before = self.position;
        if self.dont_sync_for_frames > 0 {
            self.dont_sync_for_frames -= 1;
        } else {
            self.position = before + (self.end_pos - before) * (delta_time * LERPS_PER_SECOND).clamp(0.0, 1.0);
        }
        if (time - TIME_STARTED_LERPING) / self.time_taken_during_lerp >= 1.0 {
            self.is_lerping = false;
        }
        self.position - before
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
            let by = own.lerp_local_dummy(time, delta_time);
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

#[cfg(test)]
mod tests {
    use sf_physics::math::{Vec3, vec3};

    use super::NetworkPlayer;

    #[test]
    fn a_package_moves_a_player_a_fifth_of_the_way_in_one_step_and_a_push_delays_it() {
        let mut player = NetworkPlayer::new(Vec3::ZERO);
        (player.is_lerping, player.end_pos, player.dont_sync_for_frames) = (true, vec3(0.0, 10.0, 0.0), 1);
        assert_eq!(player.lerp_local_dummy(0.01, 0.02), Vec3::ZERO);
        assert!(player.is_lerping);
        assert!((player.lerp_local_dummy(0.02, 0.02).y - 2.0).abs() < 1e-6);
        assert!(!player.is_lerping);
    }
}

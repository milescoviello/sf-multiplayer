use sf_physics::math::Vec3;
use sf_physics::unity::look_along;
use sf_physics::{BodyId, Push};
use sf_stage::Stage;

use crate::weapon::{NetworkShot, ShotBy};
use crate::{BlockHandler, Brawl, Clips, Controller, Fighting, HealthHandler, Stance, Toss, Weapon};

#[derive(Clone, Debug)]
pub(crate) struct PackageFire {
    shots: std::vec::IntoIter<NetworkShot>,
    weapon_after: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SnakeShot {
    pub shooter: usize,
    pub device: u64,
    pub sync_index: Option<u16>,
}

impl Brawl {
    pub fn set_new_look_rotation(&mut self, player: usize, rotation: [f32; 2]) {
        Controller::set_new_look_rotation(&mut self.fighters[player].aim, rotation);
    }

    pub fn take_local_control(&mut self, player: usize) {
        self.fighters[player].controller.take_local_control();
    }

    pub fn set_new_movement_type(&mut self, player: usize, movement_type: u8) {
        self.fighters[player].controller.set_new_movement_type(movement_type);
    }

    pub fn set_new_left_stick_y_value(&mut self, player: usize, y_value: f32) {
        self.fighters[player].standing.set_new_left_stick_y_value(y_value);
    }

    pub fn take_fight_state(&mut self, player: usize) -> Stance {
        let own = &mut self.fighters[player];
        own.fighting.fight_state(&own.block_handler)
    }

    pub fn set_fight_state(&mut self, stage: &mut Stage, player: usize, stance: Stance) {
        Fighting::set_fight_state(&mut self.fighters[player], &self.anatomy, &mut stage.random, stance);
    }

    pub fn do_block(&mut self, stage: &mut Stage, player: usize) {
        BlockHandler::do_block(self, &mut stage.random, player);
    }

    pub fn play_punch_sound(&mut self, stage: &mut Stage, player: usize) {
        const SHAKES: f32 = 15.0;
        let own = &mut self.fighters[player];
        let Some(clips) = own.first_punch_force().map(|own| own.clips) else { return };
        own.play_one_shot(&mut stage.random, Clips::Punches { weapon: None }, clips, 1.0);
        own.shakes.push(own.aim.forward * SHAKES * 0.02);
    }

    pub fn network_pick_up_weapon(&mut self, stage: &mut Stage, player: usize, weapon: Option<usize>) {
        let own = &mut self.fighters[player];
        if weapon == own.held.as_ref().map(|held| held.weapon) {
            return;
        }
        match weapon.filter(|weapon| *weapon < self.anatomy.armory.len()) {
            Some(weapon) => Fighting::pick_up_weapon(own, &self.anatomy, stage, weapon, self.delta_time),
            None => Fighting::dissarm(own, stage),
        }
        self.lay_down_what_was_tossed(stage);
        self.note_the_weapons();
    }

    pub fn fire_packages(
        &mut self,
        stage: &mut Stage,
        player: usize,
        shots: Vec<NetworkShot>,
        weapon_after: Option<usize>,
    ) {
        self.start_firing(stage, player, shots, weapon_after);
        self.make_what_was_shot(stage, player);
    }

    pub(crate) fn start_firing(
        &mut self,
        stage: &mut Stage,
        player: usize,
        shots: Vec<NetworkShot>,
        weapon_after: Option<usize>,
    ) {
        if shots.is_empty() {
            Fighting::attack(&mut self.fighters[player], &self.anatomy, stage);
            self.lay_down_what_was_tossed(stage);
            self.network_pick_up_weapon(stage, player, weapon_after);
            return;
        }
        self.go_on_firing(stage, player, PackageFire { shots: shots.into_iter(), weapon_after });
    }

    fn go_on_firing(&mut self, stage: &mut Stage, player: usize, mut fire: PackageFire) {
        let own = &mut self.fighters[player];
        if let Some(shot) = fire.shots.next() {
            Weapon::shoot(own, &self.anatomy, stage, ShotBy::Message(shot));
            own.fighting.package_fires.push(fire);
        } else {
            self.network_pick_up_weapon(stage, player, fire.weapon_after);
        }
    }

    pub(crate) fn go_on_firing_packages(&mut self, stage: &mut Stage) {
        for player in 0..self.fighters.len() {
            for fire in std::mem::take(&mut self.fighters[player].fighting.package_fires) {
                self.go_on_firing(stage, player, fire);
            }
        }
    }

    pub fn spins_when_thrown(&self, weapon: usize) -> bool {
        self.anatomy.armory.get(weapon).is_some_and(|armament| armament.settings.spins_when_thrown)
    }

    pub fn network_throw_weapon(
        &mut self,
        stage: &mut Stage,
        player: usize,
        weapon: usize,
        [at, toward, aim]: [Vec3; 3],
    ) -> Option<BodyId> {
        let own = &mut self.fighters[player];
        own.play_one_shot(&mut stage.random, Clips::Throws, own.fighting.throws, 1.0);
        let in_the_hand = own.held.as_ref().map(|held| held.weapon);
        let spins = in_the_hand.is_some_and(|held| self.spins_when_thrown(held));
        self.lay(stage, weapon, at, look_along(toward), Toss::thrown_by(player, aim, spins))
    }

    pub fn network_throw_an_empty_weapon(
        &mut self,
        stage: &mut Stage,
        player: usize,
        weapon: usize,
        [at, degrees]: [Vec3; 2],
    ) {
        self.lay_empty(stage, weapon, at, [degrees.y, degrees.z]);
        Fighting::dissarm(&mut self.fighters[player], stage);
    }

    pub fn forced_die(&mut self, stage: &mut Stage, player: usize, unscaled_time: f64) {
        HealthHandler::forced_die(&mut self.fighters[player], &self.anatomy, stage, unscaled_time);
        self.lay_what_was_dropped_by(&stage.scene, player);
    }

    pub fn leap(&mut self, stage: &mut Stage, weapon: BodyId, [velocity, spin]: [Vec3; 2], fastest_spin: f32) {
        stage.stop_constant_forces(weapon);
        let own = &mut stage.scene.bodies[weapon];
        own.shove(velocity, Push::Velocity);
        own.twist(spin, Push::Velocity);
        own.top_spin = fastest_spin;
    }

    pub fn place_of_the_root(&self, player: usize) -> Vec3 {
        self.fighters[player].holder.place().position
    }

    pub fn move_the_root_to(&mut self, stage: &mut Stage, player: usize, place: Vec3) {
        let by = place - self.place_of_the_root(player);
        if by != Vec3::ZERO {
            self.fighters[player].move_the_root_by(&self.anatomy, stage, by);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use sf_physics::math::vec3;

    use super::NetworkShot;
    use crate::puppet::{GUN, two_players};
    use crate::{Brawl, Moment};

    const FRAME: Moment = Moment { seconds: 0.02, real_seconds: 0.02 };

    fn take_a_gun(brawl: &mut Brawl, stage: &mut sf_stage::Stage) {
        brawl.fighters.iter_mut().for_each(|own| own.controller.has_control = false);
        brawl.network_pick_up_weapon(stage, 0, Some(GUN));
        assert!(brawl.fighters[0].held.is_some());
    }

    #[test]
    fn the_second_shot_of_a_message_is_there_at_the_end_of_the_frame() {
        let (mut stage, mut brawl) = two_players(true);
        take_a_gun(&mut brawl, &mut stage);
        let shot = |up: f32| NetworkShot { from: vec3(0.0, up, 0.0), toward: vec3(0.0, 0.0, 1.0), sync_index: None };
        let underway = brawl.start_the_update(&mut stage, FRAME);
        brawl.fire_packages(&mut stage, 0, vec![shot(1.0), shot(2.0)], None);
        brawl.finish_the_update(&mut stage, underway);
        assert_eq!((brawl.volleys.len(), brawl.fighters[0].held.is_some()), (1, true));
        brawl.end_of_frame(&mut stage);
        assert_eq!((brawl.volleys.len(), brawl.fighters[0].held.is_some()), (2, true));
        brawl.update(&mut stage, FRAME);
        brawl.end_of_frame(&mut stage);
        assert_eq!((brawl.volleys.len(), brawl.fighters[0].held.is_some()), (2, false));
    }

    #[test]
    fn a_weapon_spins_like_the_one_in_the_hand_of_who_throws_it() {
        for (is_held, spins) in [(true, true), (false, false)] {
            let (mut stage, mut brawl) = two_players(true);
            Arc::make_mut(&mut brawl.anatomy.armory)[GUN].settings.spins_when_thrown = true;
            if is_held {
                take_a_gun(&mut brawl, &mut stage);
            }
            let way = [vec3(0.0, 3.0, 0.0), vec3(0.0, 0.0, 1.0), vec3(0.0, 0.0, 1.0)];
            let thrown = brawl.network_throw_weapon(&mut stage, 0, GUN, way).expect("a weapon");
            stage.step();
            assert_eq!(stage.scene.bodies[thrown].spin.x > 1.0, spins);
        }
    }

    #[test]
    fn who_has_to_die_leaves_the_weapon_where_it_was_held() {
        let (mut stage, mut brawl) = two_players(true);
        take_a_gun(&mut brawl, &mut stage);
        brawl.forced_die(&mut stage, 0, 1.0);
        assert_eq!((brawl.loose.len(), brawl.fighters[0].held.is_none()), (1, true));
    }
}

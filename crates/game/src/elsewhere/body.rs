use sf_characters::{Fighting, HealthHandler, Limb, NetworkShot, PushKind, Stance};
use sf_physics::math::Vec3;

use super::OnScreen;
use crate::game::Game;
use crate::multiplayer_manager::Shared;
use crate::multiplayer_manager::arriving::on_weapon_there;
use crate::network_player::NetworkPlayer;
use crate::network_player::body::{Achievement, Body, ThrownByNetwork};
use crate::network_player::packages::{ATTACKING, ProjectilePackage};

const NO_WEAPON: u8 = 0;
const BLOCKING: u8 = 2;
pub(super) const NO_SNAKE: u16 = u16::MAX;

fn weapon_at(index: u8) -> Option<usize> {
    (index != NO_WEAPON).then(|| usize::from(index) - 1)
}

impl Game {
    fn place_of_the_limb(&self, player: usize, limb: Limb) -> Vec3 {
        self.stage.scene.place_of_the_object(self.brawl.fighters[player].bodies[limb as usize]).position
    }
}

impl Body for Game {
    fn network_player(&mut self, player: usize) -> &mut NetworkPlayer {
        self.network_players.entry(player).or_default()
    }

    fn destroy_network_player(&mut self, player: usize) {
        self.network_players.remove(&player);
    }

    fn is_dead(&self, player: usize) -> bool {
        self.brawl.fighters[player].info.is_dead
    }

    fn has_control(&self, player: usize) -> bool {
        self.brawl.fighters[player].controller.has_control
    }

    fn damager_of(&self, player: usize) -> Option<usize> {
        self.brawl.fighters[player].controller.damager
    }

    fn place_of(&self, player: usize) -> Vec3 {
        self.brawl.place_of_the_root(player)
    }

    fn move_to(&mut self, player: usize, place: Vec3) {
        self.brawl.move_the_root_to(&mut self.stage, player, place);
    }

    fn places_of_the_limbs(&self, player: usize) -> Vec<Vec3> {
        let bodies = self.brawl.fighters[player].bodies.iter();
        bodies.map(|body| self.stage.scene.place_of_the_object(*body).position).collect()
    }

    fn place_of_the_hip(&self, player: usize) -> Vec3 {
        self.place_of_the_limb(player, Limb::Hip)
    }

    fn velocity_of_the_hip(&self, player: usize) -> Vec3 {
        self.stage.scene.bodies[self.brawl.fighters[player].bodies[Limb::Hip as usize]].velocity
    }

    fn hold_the_limbs(&mut self, player: usize, are_held: bool) {
        self.brawl.fighters[player].hold(&self.brawl.anatomy, &mut self.stage, are_held);
    }

    fn add_force(&mut self, player: usize, limb: usize, force: Vec3, mode: PushKind) {
        if let Some(limb) = Limb::ALL.get(limb) {
            self.brawl.fighters[player].push(&mut self.stage.scene, *limb, force, mode);
        }
    }

    fn look_rotation(&self, player: usize) -> [f32; 2] {
        let forward = self.brawl.fighters[player].aim.forward;
        [forward.y, forward.z]
    }

    fn take_movement_state(&mut self, player: usize) -> u8 {
        self.brawl.fighters[player].controller.movement_state()
    }

    fn stick_y(&self, player: usize) -> f32 {
        self.brawl.fighters[player].input.movement[1]
    }

    fn set_new_look_rotation(&mut self, player: usize, rotation: [f32; 2]) {
        self.brawl.set_new_look_rotation(player, rotation);
    }

    fn set_new_movement_type(&mut self, player: usize, movement_type: u8) {
        self.brawl.set_new_movement_type(player, movement_type);
    }

    fn set_new_left_stick_y_value(&mut self, player: usize, y_value: f32) {
        self.brawl.set_new_left_stick_y_value(player, y_value);
    }

    fn take_fight_state(&mut self, player: usize) -> u8 {
        match self.brawl.take_fight_state(player) {
            Stance::Idle => 0,
            Stance::Attacks => ATTACKING,
            Stance::Blocks => BLOCKING,
        }
    }

    fn current_weapon_index(&self, player: usize) -> u8 {
        self.brawl.fighters[player].held.as_ref().map_or(NO_WEAPON, |held| held.weapon as u8 + 1)
    }

    fn get_projectile_packages(&mut self, player: usize) -> Vec<ProjectilePackage> {
        self.projectile_packages.remove(&player).unwrap_or_default()
    }

    fn set_fight_state(&mut self, player: usize, state: u8) {
        let stance = match state {
            0 => Stance::Idle,
            ATTACKING => Stance::Attacks,
            BLOCKING => Stance::Blocks,
            _ => return,
        };
        self.brawl.set_fight_state(&mut self.stage, player, stance);
    }

    fn fire_packages(&mut self, player: usize, packages: &[ProjectilePackage], weapon_type: u8) {
        let shot = |own: &ProjectilePackage| NetworkShot {
            from: own.shoot_position.to_vector3(),
            toward: own.shoot_vector.to_vector3(),
            sync_index: (own.sync_index != NO_SNAKE).then_some(own.sync_index),
        };
        let shots = packages.iter().map(shot).collect();
        self.brawl.fire_packages(&mut self.stage, player, shots, weapon_at(weapon_type));
    }

    fn network_pick_up_weapon(&mut self, player: usize, index: u8) {
        self.brawl.network_pick_up_weapon(&mut self.stage, player, weapon_at(index));
    }

    fn network_throw_weapon(&mut self, player: usize, thrown: ThrownByNetwork) {
        let ThrownByNetwork { weapon_index, position, rotation, aim_vector, spawn_index, sync_index, .. } = thrown;
        let Some(weapon) = weapon_at(weapon_index) else { return };
        if thrown.just_drop {
            self.brawl.network_throw_an_empty_weapon(&mut self.stage, player, weapon, [position, rotation]);
            return;
        }
        let way = [position, rotation, aim_vector];
        if let Some(body) = self.brawl.network_throw_weapon(&mut self.stage, player, weapon, way) {
            let weapon = Shared::Loose(body);
            self.meet_a_synced_object(weapon);
            on_weapon_there(self, weapon, spawn_index, sync_index, true);
        }
        Fighting::follow_through_a_throw(&mut self.brawl.fighters[player], &mut self.stage);
    }

    fn take_damage(&mut self, player: usize, damage: f32, attacker: u8, _: bool) {
        let attacker = self.multiplayer_manager.players.get(usize::from(attacker)).copied().flatten();
        HealthHandler::take_damage_from_network(&mut self.brawl, &mut self.stage, player, damage, attacker);
    }

    fn on_fall_out(&mut self, player: usize) {
        self.show(OnScreen::FellOut { player });
    }

    fn bleed(&mut self, player: usize, place: Vec3, toward: Vec3) {
        self.show(OnScreen::Bleeds { player, place, toward });
    }

    fn play_the_fall(&mut self, player: usize, rotation: [f32; 4], place: Vec3) {
        self.show(OnScreen::Falls { player, rotation, place });
    }

    fn play_punch_sound(&mut self, player: usize) {
        self.brawl.play_punch_sound(&mut self.stage, player);
    }

    fn shows_chat(&self) -> bool {
        const OFF: i32 = 1;
        self.options.chat != OFF
    }

    fn enable_chat(&mut self, player: usize, is_enabled: bool) {
        self.show(OnScreen::ChatIsEnabled { player, is_enabled });
    }

    fn talk(&mut self, player: usize, text: &str) {
        const SHAKE: Vec3 = Vec3 { x: 0.0, y: 0.3, z: 0.0 };
        self.brawl.shakes.push(SHAKE);
        self.show(OnScreen::Talks { player, text: text.into() });
    }

    fn unlock_achievement(&mut self, achievement: Achievement) {
        self.show(OnScreen::Unlocks(achievement));
    }
}

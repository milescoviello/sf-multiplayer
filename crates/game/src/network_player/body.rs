use sf_characters::PushKind;
use sf_physics::math::Vec3;

use super::NetworkPlayer;
use super::packages::ProjectilePackage;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ThrownByNetwork {
    pub just_drop: bool,
    pub weapon_index: u8,
    pub position: Vec3,
    pub rotation: Vec3,
    pub aim_vector: Vec3,
    pub spawn_index: u16,
    pub sync_index: u16,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Achievement {
    Ricochet,
}

pub trait Body {
    fn network_player(&mut self, player: usize) -> &mut NetworkPlayer;
    fn destroy_network_player(&mut self, player: usize);
    fn is_dead(&self, player: usize) -> bool;
    fn has_control(&self, player: usize) -> bool;
    fn damager_of(&self, player: usize) -> Option<usize>;

    fn place_of(&self, player: usize) -> Vec3;
    fn move_to(&mut self, player: usize, place: Vec3);
    fn places_of_the_limbs(&self, player: usize) -> Vec<Vec3>;
    fn place_of_the_hip(&self, player: usize) -> Vec3;
    fn velocity_of_the_hip(&self, player: usize) -> Vec3;
    fn set_is_kinematic(&mut self, player: usize, limb: usize, is_kinematic: bool);
    fn add_force(&mut self, player: usize, limb: usize, force: Vec3, mode: PushKind);

    fn look_rotation(&self, player: usize) -> [f32; 2];
    fn take_movement_state(&mut self, player: usize) -> u8;
    fn stick_y(&self, player: usize) -> f32;
    fn set_new_look_rotation(&mut self, player: usize, rotation: [f32; 2]);
    fn set_new_movement_type(&mut self, player: usize, movement_type: u8);
    fn set_new_left_stick_y_value(&mut self, player: usize, y_value: f32);

    fn take_fight_state(&mut self, player: usize) -> u8;
    fn current_weapon_index(&self, player: usize) -> u8;
    fn get_projectile_packages(&mut self, player: usize) -> Vec<ProjectilePackage>;
    fn set_fight_state(&mut self, player: usize, state: u8);
    fn fire_packages(&mut self, player: usize, packages: &[ProjectilePackage], weapon_type: u8);
    fn network_pick_up_weapon(&mut self, player: usize, index: u8);
    fn network_throw_weapon(&mut self, player: usize, thrown: ThrownByNetwork);
    fn take_damage(&mut self, player: usize, damage: f32, attacker: u8, has_control: bool);
    fn on_fall_out(&mut self, player: usize);

    fn bleed(&mut self, player: usize, place: Vec3, toward: Vec3);
    fn play_the_fall(&mut self, player: usize, rotation: [f32; 4], place: Vec3);
    fn play_punch_sound(&mut self, player: usize);
    fn shows_chat(&self) -> bool;
    fn enable_chat(&mut self, player: usize, is_enabled: bool);
    fn talk(&mut self, player: usize, text: &str);
    fn unlock_achievement(&mut self, achievement: Achievement);
}

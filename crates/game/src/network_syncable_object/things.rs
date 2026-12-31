use sf_characters::PushKind;
use sf_physics::math::Vec3;

use super::NetworkSyncableObject;
use crate::multiplayer_manager::Shared;

pub trait Things {
    fn syncable(&mut self, object: Shared) -> &mut NetworkSyncableObject;
    fn synced_objects_without_weapons(&self) -> Vec<Shared>;
    fn is_active_and_enabled(&self, object: Shared) -> bool;
    fn match_time(&self) -> f32;

    fn has_a_snake(&self, object: Shared) -> bool;
    fn network_force_new_target(&mut self, object: Shared, player: Option<usize>);

    fn current_position_index(&self, object: Shared) -> Option<u8>;
    fn set_new_position_index(&mut self, object: Shared, index: u8);

    fn place_and_up_of(&self, object: Shared) -> [Vec3; 2];
    fn move_object(&mut self, object: Shared, place: Vec3);
    fn turn_object(&mut self, object: Shared, from: Vec3, toward: Vec3, radians: f32);

    fn init_rigid_bodies(&mut self, object: Shared);
    fn count_of_bodies(&self, object: Shared) -> usize;
    fn is_kinematic(&self, object: Shared) -> bool;
    fn set_body_kinematic(&mut self, object: Shared, body: usize, is_kinematic: bool);
    fn add_force_to_body(&mut self, object: Shared, body: usize, force: Vec3, mode: PushKind);
    fn network_force_destruction(&mut self, object: Shared, force: Vec3, multiplier: f32);
}

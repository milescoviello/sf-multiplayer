use sf_physics::math::Vec3;
use sf_physics::script::length;

use super::chunk::FracturedChunk;
use super::fractured_object::{Blast, FracturedObject, Surroundings};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckDynamicCollision;

impl CheckDynamicCollision {
    pub fn start(object: &mut FracturedObject) {
        if let Some(collider) = &mut object.collider {
            collider.is_enabled = true;
        }
        Self::enable_object_colliders(object, false);
    }

    pub fn on_collision_enter(
        object: &mut FracturedObject,
        contact: Option<Vec3>,
        relative_velocity: Vec3,
        mass: Option<f32>,
        around: &mut impl Surroundings,
    ) {
        let Some(position) = contact else { return };
        let force = length(relative_velocity);
        let least = object.events.detach_min_velocity;
        if force <= least || mass.unwrap_or(f32::INFINITY) <= least {
            return;
        }
        if let Some(collider) = &mut object.collider {
            collider.is_enabled = false;
        }
        object.is_kinematic = object.is_kinematic.map(|_| true);
        Self::enable_object_colliders(object, true);
        object.explode(Blast { position, force }, around);
    }

    fn enable_object_colliders(object: &mut FracturedObject, is_enabled: bool) {
        for collider in object.chunks.iter_mut().flatten().flat_map(FracturedChunk::colliders_mut) {
            collider.is_enabled = is_enabled;
            collider.is_trigger &= !is_enabled;
        }
    }
}

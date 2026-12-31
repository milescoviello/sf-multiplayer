use sf_physics::math::{Vec3, vec3};
use sf_physics::script::lerp;

use super::fractured_object::{Blast, BlastWithin, FracturedObject, Surroundings};

#[derive(Clone, Copy, Debug)]
pub struct ExplosionSource {
    pub influence_radius: f32,
    pub force: f32,
    pub check_structure_integrity: bool,
    pub move_manually: bool,
    pub path: [Vec3; 2],
    pub move_duration: f32,
    pub start_time: f32,
}

impl Default for ExplosionSource {
    fn default() -> Self {
        Self {
            influence_radius: 1.0,
            force: 1.0,
            check_structure_integrity: false,
            move_manually: false,
            path: [Vec3::ZERO; 2],
            move_duration: 2.0,
            start_time: 0.0,
        }
    }
}

impl ExplosionSource {
    pub fn start(&mut self, time: f32) {
        self.start_time = time;
    }

    pub fn update<'a>(
        &self,
        position: &mut Vec3,
        time: f32,
        objects: impl IntoIterator<Item = &'a mut FracturedObject>,
        around: &mut impl Surroundings,
    ) {
        if !self.move_manually {
            let share = ((f64::from(time) - f64::from(self.start_time)) / f64::from(self.move_duration)) as f32;
            let share = share.clamp(0.0, 1.0);
            let [from, to] = self.path;
            *position = vec3(lerp(from.x, to.x, share), lerp(from.y, to.y, share), lerp(from.z, to.z, share));
        }
        let within = BlastWithin {
            blast: Blast { position: *position, force: self.force },
            radius: self.influence_radius,
            plays_sound: false,
            instances_prefabs: true,
            also_explodes_free: false,
            checks_structure_integrity_after: self.check_structure_integrity,
        };
        for object in objects {
            object.explode_within(within, around);
        }
    }
}

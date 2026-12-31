use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::unity::{Local, Object, between, from_euler_degrees, look_along, stored_rotation};
use sf_physics::{Scene, script};

use super::Fighter;
use super::rig::{FORWARD, RIGHT};
use crate::anatomy::{Anatomy, Limb};

const UNIT: Vec3 = vec3(1.0, 1.0, 1.0);

#[derive(Clone, Debug)]
pub struct Aim {
    pub forward: Vec3,
    pub(crate) helper: Vec3,
    holder: Object,
    from: Vec3,
    at: Vec3,
    rotation: Quat,
    distance: f32,
}

impl Aim {
    pub fn new(anatomy: &Anatomy, holder: Object, neck: Vec3) -> Self {
        let mut aim = Self {
            forward: FORWARD,
            helper: FORWARD,
            holder,
            from: Vec3::ZERO,
            at: Vec3::ZERO,
            rotation: anatomy.aim_starts_at,
            distance: anatomy.aim_distance,
        };
        aim.carry_to(neck);
        aim.helper = aim.forward;
        aim
    }

    #[cfg(test)]
    pub(crate) fn looking_ahead(holder: Object, at: Vec3, distance: f32) -> Self {
        let (forward, rotation) = (FORWARD, Quat::IDENTITY);
        let mut aim = Self { forward, helper: forward, holder, from: at, at, rotation, distance };
        aim.place();
        aim
    }

    #[cfg(test)]
    pub(crate) fn turned(mut self, rotation: Quat) -> Self {
        self.set(rotation);
        self
    }

    pub fn rotation(&self) -> Quat {
        self.rotation
    }

    pub fn at(&self) -> Vec3 {
        self.at
    }

    pub(crate) fn look_along(&mut self, toward: Vec3) {
        self.set(look_along(toward));
    }

    pub(crate) fn look_slowly_along(&mut self, toward: Vec3, share: f32) {
        self.set(between(self.rotation, look_along(toward), share.clamp(0.0, 1.0)));
    }

    pub(crate) fn away_to(&self, [y, z]: [f32; 2]) -> Vec3 {
        vec3(0.0, y, z) - self.holder.point(self.from)
    }

    pub(super) fn carry_to(&mut self, neck: Vec3) {
        self.from = self.holder.inverse_point(neck);
        self.place();
    }

    pub(super) fn hang_from(&mut self, holder: Object) {
        self.holder = holder;
        self.place();
    }

    pub(super) fn move_by(&mut self, by: Vec3) {
        self.carry_to(self.holder.point(self.from) + by);
    }

    fn base(&self, rotation: Quat) -> Object {
        self.holder.holding(Local { position: self.from, rotation, scale: UNIT })
    }

    fn target(&self, base: &Object) -> Transform {
        let position = vec3(0.0, 0.0, self.distance);
        base.place_of_a_child(Local { position, rotation: Quat::IDENTITY, scale: UNIT })
    }

    fn place(&mut self) {
        let target = self.target(&self.base(self.rotation));
        (self.at, self.forward) = (target.position, script::turn_vector(target.rotation, FORWARD));
    }

    fn set(&mut self, rotation: Quat) {
        self.rotation = stored_rotation(rotation);
        self.place();
    }

    pub(crate) fn stay_in_the_plane(&mut self) -> [f32; 2] {
        let Vec3 { y, z, .. } = script::turn_vector(self.rotation, FORWARD);
        self.set(look_along(vec3(0.0, y, z)));
        [y, z]
    }

    /// Slow weapons turn by the same step every frame, so their aim trembles around where it should be, and the last
    /// digits decide to which side it goes first.
    pub(crate) fn turn_toward(&mut self, wanted: Vec3, degrees: f32) {
        let there = self.target(&self.base(stored_rotation(look_along(wanted))));
        self.helper = script::turn_vector(there.rotation, FORWARD);
        let is_above = self.base(self.rotation).inverse_point(there.position).y > 0.0;
        let step = RIGHT * if is_above { -degrees } else { degrees };
        self.set(script::turn_turn(self.rotation, from_euler_degrees(step.to_array())));
    }
}

impl Fighter {
    pub(super) fn carry_the_aim(&mut self, scene: &Scene) {
        let neck = scene.place_of_the_object(self.body(Limb::Neck)).position;
        self.aim.carry_to(neck);
    }
}

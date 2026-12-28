use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::unity::{Local, Object, from_euler_degrees, look_along, stored_rotation};
use sf_physics::{Scene, script};

use super::rig::{FORWARD, RIGHT};
use super::{Fighter, Input};
use crate::Weapon;
use crate::anatomy::{Anatomy, Limb};

const STICK_AIMS: f32 = 0.1;
const UNIT: Vec3 = vec3(1.0, 1.0, 1.0);

#[derive(Clone, Debug)]
pub struct Aim {
    pub forward: Vec3,
    pub wanted: Vec3,
    helper: Vec3,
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
            wanted: FORWARD,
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

    pub fn rotation(&self) -> Quat {
        self.rotation
    }

    pub fn at(&self) -> Vec3 {
        self.at
    }

    pub(super) fn throws_toward(&self, weapon: Option<&Weapon>) -> Vec3 {
        const HEAVY_UP_TO: f32 = 1000.0;
        if weapon.is_some_and(|weapon| weapon.gradual_rotation_speed <= HEAVY_UP_TO) {
            self.helper
        } else {
            self.forward
        }
    }

    pub(super) fn turn_to(&mut self, wanted: Vec3) {
        self.wanted = wanted;
        self.set(look_along(wanted));
    }

    pub(super) fn carry_to(&mut self, neck: Vec3) {
        self.from = self.holder.inverse_point(neck);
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
        base.holding(Local { position, rotation: Quat::IDENTITY, scale: UNIT }).place()
    }

    fn place(&mut self) {
        let target = self.target(&self.base(self.rotation));
        (self.at, self.forward) = (target.position, script::turn_vector(target.rotation, FORWARD));
    }

    fn set(&mut self, rotation: Quat) {
        self.rotation = stored_rotation(rotation);
        self.place();
    }

    fn stay_in_the_plane(&mut self) {
        let forward = script::turn_vector(self.rotation, FORWARD);
        self.set(look_along(vec3(0.0, forward.y, forward.z)));
    }

    /// Slow weapons turn by the same step every frame, so their aim trembles around where it should be, and the last
    /// digits decide to which side it goes first.
    fn turn_toward(&mut self, wanted: Vec3, degrees: f32) {
        let there = self.target(&self.base(stored_rotation(look_along(wanted))));
        self.helper = script::turn_vector(there.rotation, FORWARD);
        let is_above = self.base(self.rotation).inverse_point(there.position).y > 0.0;
        let step = RIGHT * if is_above { -degrees } else { degrees };
        self.wanted = wanted;
        self.set(script::turn_turn(self.rotation, from_euler_degrees(step.to_array())));
    }
}

fn is_moved([x, y]: [f32; 2]) -> bool {
    f64::from(x).hypot(f64::from(y)) > f64::from(STICK_AIMS)
}

impl Fighter {
    pub(super) fn take_aim(&mut self, anatomy: &Anatomy, input: &Input, seconds: f32) {
        const AT_ONCE: f32 = 10_000.0;
        let stick = [input.aim, input.movement].into_iter().find(|stick| is_moved(*stick));
        if let Some([across, up]) = stick {
            let wanted = vec3(0.0, up, -across);
            match self.armament(anatomy).map(|armament| armament.settings.gradual_rotation_speed) {
                Some(speed) if speed <= AT_ONCE => self.aim.turn_toward(wanted, speed * seconds),
                _ => self.aim.turn_to(wanted),
            }
        }
        self.aim.stay_in_the_plane();
    }

    pub(super) fn carry_the_aim(&mut self, scene: &Scene) {
        let neck = self.holder.kept(&scene.bodies[self.body(Limb::Neck)].pose()).position;
        self.aim.carry_to(neck - self.just_blinked_by);
    }
}

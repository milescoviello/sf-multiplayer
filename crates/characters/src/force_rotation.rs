use sf_maps::Result;
use sf_maps::managed::Record;
use sf_physics::math::{Quat, Vec3};
use sf_physics::script::clamp;
use sf_physics::unity::rotate_in_the_world;

use super::FromScript;

#[derive(Clone, Copy, Debug)]
pub struct ForceRotation {
    pub turn_speed: f32,
    pub friction: f32,
    pub cap: f32,
    pub ai_target: bool,
    pub enabled: bool,
    pub(crate) rotation_velocity: f32,
}

impl Default for ForceRotation {
    fn default() -> Self {
        Self { turn_speed: 0.0, friction: 0.95, cap: 0.5, ai_target: false, enabled: true, rotation_velocity: 0.0 }
    }
}

impl ForceRotation {
    pub fn fixed_update(&mut self, rotation: Quat, target_seen_from_here: Vec3) -> Quat {
        if self.enabled {
            self.rotation_velocity += clamp(target_seen_from_here.y, -self.cap, self.cap);
        }
        self.rotation_velocity *= self.friction;
        rotate_in_the_world(rotation, [self.rotation_velocity * self.turn_speed, 0.0, 0.0])
    }

    pub fn enable(&mut self) {
        self.enabled = true;
    }

    pub fn disable(&mut self) {
        self.enabled = false;
    }
}

impl FromScript for ForceRotation {
    const SCRIPT: &'static str = "ForceRotation";

    fn from_values(values: &Record) -> Result<Self> {
        Ok(Self {
            turn_speed: values.number("turnSpeed")?,
            friction: values.number("friction")?,
            cap: values.number("cap")?,
            ai_target: values.flag("aiTarget")?,
            ..Self::default()
        })
    }
}

use sf_physics::math::{Vec3, vec3};

#[derive(Clone, Copy, Debug, Default)]
pub struct ExampleWheelController {
    pub acceleration: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Arrows {
    pub up: bool,
    pub down: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Driven {
    pub relative_torque: Option<Vec3>,
    pub motion_amount: f32,
}

impl ExampleWheelController {
    pub const MAX_ANGULAR_VELOCITY: f32 = 100.0;

    pub fn update(&self, arrows: Arrows, angular_velocity: Vec3) -> Driven {
        const MOST_MOTION: f32 = 0.25;
        let torque = |sign: f32| vec3(sign * self.acceleration, 0.0, 0.0);
        let relative_torque = if arrows.up {
            Some(torque(-1.0))
        } else if arrows.down {
            Some(torque(1.0))
        } else {
            None
        };
        let turned = -angular_velocity.x / Self::MAX_ANGULAR_VELOCITY;
        Driven { relative_torque, motion_amount: turned.clamp(-MOST_MOTION, MOST_MOTION) }
    }
}

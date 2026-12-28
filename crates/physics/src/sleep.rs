use crate::math::{Transform, Vec3};

const FULL: f32 = 20.0 * 0.02;

#[derive(Clone, Copy, Debug)]
pub struct Sleep {
    pub asleep: bool,
    seconds_left: f32,
    moved: Vec3,
    turned: Vec3,
}

pub struct Moving {
    pub velocity: Vec3,
    pub spin: Vec3,
    pub inverse_mass: f32,
    pub inverse_inertia: Vec3,
    pub neighbours: u32,
}

impl Default for Sleep {
    fn default() -> Self {
        Self { asleep: false, seconds_left: FULL, moved: Vec3::ZERO, turned: Vec3::ZERO }
    }
}

impl Sleep {
    pub const RESTING: Self = Self { asleep: true, seconds_left: 0.0, moved: Vec3::ZERO, turned: Vec3::ZERO };

    pub fn disturb(&mut self) {
        self.seconds_left = self.seconds_left.max(FULL);
    }

    pub fn is_due(&self) -> bool {
        self.seconds_left == 0.0
    }

    pub fn count_down(&mut self, body: &Moving, center: &Transform, threshold: f32, seconds: f32) {
        if self.seconds_left < FULL * 0.5 || self.seconds_left < seconds {
            self.moved += body.velocity;
            self.turned += center.rotation.rotate_inverse(body.spin);
            let inertia = body.inverse_inertia.map(|inverse| if inverse > 0.0 { 1.0 / inverse } else { 1.0 });
            let inverse_mass = if body.inverse_mass == 0.0 { 1.0 } else { body.inverse_mass };
            let turning = self.turned.multiply(self.turned).dot(inertia) * inverse_mass;
            let energy = f32::midpoint(turning, self.moved.magnitude_squared());
            let crowd = (1 + body.neighbours) as f32;
            let most = crowd * threshold;
            if energy >= most {
                let share = if most == 0.0 { 2.0 } else { (energy / most).min(2.0) };
                (self.moved, self.turned) = (Vec3::ZERO, Vec3::ZERO);
                self.seconds_left = share * 0.5 * FULL + seconds * (crowd - 1.0);
                return;
            }
        }
        self.seconds_left = (self.seconds_left - seconds).max(0.0);
        if self.is_due() {
            (self.moved, self.turned) = (Vec3::ZERO, Vec3::ZERO);
        }
    }
}

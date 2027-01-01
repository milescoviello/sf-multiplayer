use std::sync::atomic::{AtomicU64, Ordering};

use crate::math::{Transform, Vec3};

const FULL: f32 = 20.0 * 0.02;

static WAKES: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Copy, Debug)]
pub struct Sleep {
    pub asleep: bool,
    seconds_left: f32,
    moved: Vec3,
    turned: Vec3,
    woken: Option<u64>,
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
        Self { asleep: false, seconds_left: FULL, moved: Vec3::ZERO, turned: Vec3::ZERO, woken: None }
    }
}

impl Sleep {
    pub const RESTING: Self =
        Self { asleep: true, seconds_left: 0.0, moved: Vec3::ZERO, turned: Vec3::ZERO, woken: None };

    pub fn disturb(&mut self) {
        if self.asleep && self.woken.is_none() {
            self.woken = Some(WAKES.fetch_add(1, Ordering::Relaxed));
        }
        self.seconds_left = self.seconds_left.max(FULL);
    }

    /// The engine numbers the touches of a body when it wakes, so who was woken first counts until the next step.
    pub(crate) fn woken_since_the_last_step(&mut self) -> Option<u64> {
        self.woken.take()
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

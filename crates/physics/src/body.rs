use crate::mass::Balance;
use crate::math::{Mat33, Quat, Transform, Vec3, vec3};
use crate::sleep::Sleep;

pub const UNITY_TOP_SPIN: f32 = 7.0;
const TOP_SPEED: f32 = 1e16;
const TOP_MOTION: f32 = 1e7;

#[derive(Clone, Copy, Debug)]
pub struct Body {
    pub center_to_world: Transform,
    pub center_in_body: Transform,
    pub velocity: Vec3,
    pub spin: Vec3,
    pub inverse_mass: f32,
    pub inverse_inertia: Vec3,
    pub drag: f32,
    pub spin_drag: f32,
    pub top_spin: f32,
    pub locks: Locks,
    pub gravity: bool,
    pub sleep: Sleep,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Locks {
    pub movement: [bool; 3],
    pub rotation: [bool; 3],
}

impl Body {
    pub fn pose(&self) -> Transform {
        self.center_to_world.child(&self.center_in_body.inverse())
    }

    pub fn set_pose(&mut self, pose: &Transform) {
        self.center_to_world = pose.child(&self.center_in_body);
    }

    pub fn set_balance(&mut self, balance: &Balance) {
        let pose = self.pose();
        self.center_in_body = balance.center;
        self.inverse_inertia = balance.inertia.map(|inertia| 1.0 / inertia);
        self.set_pose(&pose);
    }

    pub fn apply_forces(&mut self, gravity: Vec3, seconds: f32) {
        if self.gravity {
            self.velocity += gravity * seconds;
        }
        let kept = |drag: f32| (1.0 - drag * seconds).max(0.0);
        self.velocity *= kept(self.drag);
        self.spin *= kept(self.spin_drag);
        self.velocity = limited(self.velocity, TOP_SPEED);
        self.spin = limited(self.spin, self.top_spin);
    }

    pub fn world_inverse_inertia(&self) -> Mat33 {
        scaled_by_rotation(&Mat33::from_quat(self.center_to_world.rotation), self.inverse_inertia)
    }

    pub fn advance(&mut self, velocity: Vec3, spin: Vec3, seconds: f32) {
        self.center_to_world.position += velocity * seconds;
        self.center_to_world.rotation = turned(self.center_to_world.rotation, spin, seconds);
    }
}

fn limited(velocity: Vec3, most: f32) -> Vec3 {
    let (squared, most_squared) = (velocity.magnitude_squared(), most * most);
    if squared > most_squared { velocity * (most_squared / squared).sqrt() } else { velocity }
}

fn turned(rotation: Quat, spin: Vec3, seconds: f32) -> Quat {
    let squared = spin.magnitude_squared();
    if squared == 0.0 {
        return rotation;
    }
    let mut speed = squared.sqrt();
    let mut spin = spin;
    if speed > TOP_MOTION {
        spin = spin * (1.0 / spin.magnitude()) * TOP_MOTION;
        speed = TOP_MOTION;
    }
    let half_turn = seconds * speed * 0.5;
    let (sine, cosine) = (f64::from(half_turn).sin() as f32, f64::from(half_turn).cos() as f32);
    let axis = spin * (sine / speed);
    let change = Quat { x: axis.x, y: axis.y, z: axis.z, w: 0.0 };
    (change * rotation + rotation * cosine).normalized()
}

fn scaled_by_rotation(rotation: &Mat33, scale: Vec3) -> Mat33 {
    let [a, b, c] = rotation.columns;
    let rows = [vec3(a.x, b.x, c.x), vec3(a.y, b.y, c.y), vec3(a.z, b.z, c.z)];
    let at = |row: usize, column: usize| {
        let (first, second) = (row.min(column), row.max(column));
        rows[first].multiply(scale).dot(rows[second])
    };
    let column = |column: usize| vec3(at(0, column), at(1, column), at(2, column));
    Mat33 { columns: [column(0), column(1), column(2)] }
}

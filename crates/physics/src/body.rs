use crate::mass::Balance;
use crate::math::{Mat33, Quat, Transform, Vec3, vec3};
use crate::sleep::Sleep;
use crate::trig::{cosine, sine};
use crate::unity::{Local, Object, pose_rotation, stored_rotation};

pub const UNITY_TOP_SPIN: f32 = 7.0;
const TOP_SPEED: f32 = 1e16;
const TOP_MOTION: f32 = 1e7;
pub(crate) const UNIT: Vec3 = vec3(1.0, 1.0, 1.0);

#[derive(Clone, Copy, Debug)]
pub struct Body {
    pub center_to_world: Transform,
    pub center_in_body: Transform,
    pub center_before: Option<Transform>,
    pub velocity: Vec3,
    pub spin: Vec3,
    pub mass: f32,
    pub inverse_mass: f32,
    pub inverse_inertia: Vec3,
    pub drag: f32,
    pub spin_drag: f32,
    pub top_spin: f32,
    pub locks: Locks,
    pub gravity: bool,
    pub is_kinematic: bool,
    pub layer: u8,
    pub push: Vec3,
    pub spin_push: Vec3,
    pub kick: Vec3,
    pub spin_kick: Vec3,
    pub sleep: Sleep,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Push {
    Force,
    Acceleration,
    Impulse,
    Velocity,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Locks {
    pub movement: [bool; 3],
    pub rotation: [bool; 3],
}

impl Locks {
    pub fn from_flags(flags: u8) -> Self {
        let on = |bit: usize| flags >> bit & 1 == 1;
        Self { movement: [on(1), on(2), on(3)], rotation: [on(4), on(5), on(6)] }
    }

    pub fn moving(&self, v: Vec3) -> Vec3 {
        free_parts(self.movement, v)
    }

    pub fn turning(&self, v: Vec3) -> Vec3 {
        free_parts(self.rotation, v)
    }
}

fn free_parts([x, y, z]: [bool; 3], v: Vec3) -> Vec3 {
    let free = |locked: bool, part: f32| if locked { 0.0 } else { part };
    vec3(free(x, v.x), free(y, v.y), free(z, v.z))
}

impl Body {
    pub fn pose(&self) -> Transform {
        self.center_to_world.child(&self.center_in_body.inverse())
    }

    pub fn set_pose(&mut self, pose: &Transform) {
        self.center_to_world = pose.child(&self.center_in_body);
    }

    /// Unity keeps the place of an object apart from its body's, and the locked part of the centre comes from there.
    pub fn held_center(&self, parent: Option<&Object>, stored: Option<Local>) -> Vec3 {
        let pose = self.pose();
        let place = match (parent, stored) {
            (None, None) => Transform { rotation: stored_rotation(pose.rotation), ..pose },
            (None, Some(Local { position, rotation, .. })) => Transform { rotation, position },
            (Some(parent), None) => parent.kept(&pose),
            (Some(parent), Some(local)) => parent.place_of_a_child(local),
        };
        place.point(self.center_in_body.position)
    }

    /// Unity does this after every weighing and every step of a body with locks. Each write rounds the place again.
    pub fn keep_locked(&mut self, held: Vec3) {
        self.center_before = None;
        self.set_pose(&self.pose());
        let own = self.center_to_world.position;
        self.center_to_world.position = self.locks.moving(own) + (held - self.locks.moving(held));
        let pose = self.pose();
        self.set_pose(&Transform { rotation: pose_rotation(pose.rotation), ..pose });
    }

    /// The engine keeps only the inverse, so a script that asks for a mass of 60 gets 59.999996.
    pub fn told_mass(&self) -> f32 {
        1.0 / self.inverse_mass
    }

    /// Unity turns a change of speed into a force with the mass it was given, and the engine divides by it again with a
    /// rounded inverse, so not even a mass of 60 cancels out. It hands changes of spin over as they are.
    pub fn shove(&mut self, by: Vec3, how: Push) {
        if by == Vec3::ZERO || self.is_kinematic {
            return;
        }
        match how {
            Push::Force => self.push += by * self.inverse_mass,
            Push::Acceleration => self.push += by * self.mass * self.inverse_mass,
            Push::Impulse => self.kick += by * self.inverse_mass,
            Push::Velocity => self.kick += by * self.mass * self.inverse_mass,
        }
        self.sleep.disturb();
    }

    pub fn twist(&mut self, by: Vec3, how: Push) {
        if by == Vec3::ZERO || self.is_kinematic {
            return;
        }
        match how {
            Push::Force => self.spin_push += self.world_inverse_inertia().transform(by),
            Push::Acceleration => self.spin_push += by,
            Push::Impulse => self.spin_kick += self.world_inverse_inertia().transform(by),
            Push::Velocity => self.spin_kick += by,
        }
        self.sleep.disturb();
    }

    /// The engine only turns a body by forces, so what is given as a speed goes through the mass first.
    pub fn shove_at(&mut self, by: Vec3, at: Vec3, how: Push) {
        let (force, how) = match how {
            Push::Acceleration => (by * self.mass, Push::Force),
            Push::Velocity => (by * self.mass, Push::Impulse),
            Push::Force | Push::Impulse => (by, how),
        };
        let center = self.pose().point(self.center_in_body.position);
        self.shove(force, how);
        self.twist((at - center).cross(force), how);
    }

    pub fn set_balance(&mut self, balance: &Balance) {
        let pose = self.pose();
        self.center_before = Some(self.center_in_body);
        self.center_in_body = balance.center;
        self.inverse_inertia = self.locks.turning(balance.inertia.map(|inertia| 1.0 / inertia));
        self.set_pose(&pose);
    }

    /// Unity makes the body in the engine anew when its object is switched, and gives it its speed without what is locked in
    /// the world, not in the body.
    pub fn forget_its_speed_on_locked_axes(&mut self) {
        self.velocity = free_parts(self.locks.movement, self.velocity);
        self.spin = free_parts(self.locks.rotation, self.spin);
    }

    pub(crate) fn weigh(&mut self, balance: &Balance, object: &Transform) {
        self.set_balance(balance);
        if self.locks.rotation.contains(&true) {
            let turn = self.pose().rotation * self.center_in_body.rotation;
            self.spin = turn.rotate(self.locks.turning(turn.rotate_inverse(self.spin)));
        }
        if self.locks != Locks::default() {
            self.keep_locked(object.point(self.center_in_body.position));
        }
    }

    pub fn apply_forces(&mut self, gravity: Vec3, seconds: f32) {
        let gravity = if self.gravity { gravity } else { Vec3::ZERO };
        self.velocity += self.kick;
        self.velocity += (gravity + self.push) * seconds;
        self.spin += self.spin_kick;
        self.spin += self.spin_push * seconds;
        (self.push, self.spin_push) = (Vec3::ZERO, Vec3::ZERO);
        (self.kick, self.spin_kick) = (Vec3::ZERO, Vec3::ZERO);
        let kept = |drag: f32| (1.0 - drag * seconds).max(0.0);
        self.velocity *= kept(self.drag);
        self.spin *= kept(self.spin_drag);
        self.velocity = limited(self.velocity, TOP_SPEED).flushed();
        self.spin = limited(self.spin, self.top_spin).flushed();
    }

    pub fn world_inverse_inertia(&self) -> Mat33 {
        scaled_by_rotation(&Mat33::from_quat(self.center_to_world.rotation), self.inverse_inertia)
    }

    pub fn advance(&mut self, velocity: Vec3, spin: Vec3, seconds: f32) {
        let position = self.center_to_world.position + (velocity * seconds).flushed();
        self.center_to_world.position = position.flushed();
        self.center_to_world.rotation = turned(self.center_to_world.rotation, spin, seconds).flushed();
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
    let axis = (spin * (sine(half_turn) / speed)).flushed();
    let change = Quat { x: axis.x, y: axis.y, z: axis.z, w: 0.0 };
    (change * rotation + rotation * cosine(half_turn)).normalized()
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

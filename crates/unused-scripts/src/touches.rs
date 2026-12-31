use sf_maps::{Drive, Give, Joint, Motion};
use sf_physics::math::Vec3;
use sf_physics::script::{clamp, distance, turn_vector};
use sf_physics::unity::Object;

const FORWARD: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };

#[derive(Clone, Copy, Debug)]
pub struct AddForceByRay {
    pub range: f32,
    pub force: f32,
}

impl AddForceByRay {
    pub const RADIUS: f32 = 0.3;

    pub fn update(&self, own: &Object, hit: Option<Vec3>, gravity: Option<&mut f32>) -> Option<Vec3> {
        let place = own.place();
        let missing = f64::from(self.range) - f64::from(distance(place.position, hit?));
        let value = clamp((missing / f64::from(self.range)) as f32, 0.0, 1.0);
        if let Some(gravity) = gravity {
            *gravity = 0.0;
        }
        Some(-turn_vector(place.rotation, FORWARD) * self.force * value)
    }
}

fn joint(linear: Motion, angular: Motion) -> Joint {
    let still = Drive { spring: 0.0, damper: 0.0, max_force: f32::MAX };
    Joint {
        file_order: 0,
        connected: None,
        anchor: [0.0; 3],
        connected_anchor: [0.0; 3],
        finds_connected_anchor: true,
        axis: [1.0, 0.0, 0.0],
        secondary_axis: [0.0, 1.0, 0.0],
        linear: [linear; 3],
        angular: [angular; 3],
        linear_limit: 0.0,
        twist_limits: [0.0; 2],
        swing_limits: [0.0; 2],
        linear_give: Give::default(),
        twist_give: Give::default(),
        swing_give: Give::default(),
        linear_drives: [still; 3],
        twist_drive: still,
        swing_drive: still,
        target_position: [0.0; 3],
        collide_connected: false,
        projection_distance: Some(0.1),
        break_force: None,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct AddJoints {
    pub break_force: f32,
}

impl Default for AddJoints {
    fn default() -> Self {
        Self { break_force: 100.0 }
    }
}

impl AddJoints {
    pub fn start(&self, rigs: usize) -> Vec<Joint> {
        let tied_to_the_one_before = |rig: usize| Joint {
            connected: Some(rig as u32 - 1),
            break_force: Some(self.break_force),
            ..joint(Motion::Locked, Motion::Locked)
        };
        (1..rigs).map(tied_to_the_one_before).collect()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct AttachObject {
    pub limit: f32,
    pub spring: f32,
    pub has_a_line: bool,
    pub other: Option<usize>,
}

impl AttachObject {
    pub fn attach(&mut self, other: usize) -> Option<Joint> {
        if self.other.is_some() {
            return None;
        }
        self.other = Some(other);
        Some(Joint {
            connected: Some(other as u32),
            linear_limit: self.limit,
            linear_give: Give { spring: self.spring, damper: 0.0 },
            ..joint(Motion::Limited, Motion::Free)
        })
    }

    pub fn update(&self, own: Vec3, place_of: impl Fn(usize) -> Vec3) -> Option<[Vec3; 2]> {
        self.other.filter(|_| self.has_a_line).map(|other| [own, place_of(other)])
    }
}

#[derive(Clone, Debug)]
pub struct BluntCollision {
    pub special_effect: String,
    pub team: i32,
}

impl BluntCollision {
    pub fn on_collision_enter(&self, has_a_body: bool, player_id: Option<i32>) -> Option<&str> {
        let is_another = player_id.is_some_and(|player| player != self.team);
        (has_a_body && is_another && !self.special_effect.is_empty()).then_some(&self.special_effect)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct CollisionParticle {
    counter: f32,
}

impl CollisionParticle {
    pub const COUNT: i32 = 15;

    pub fn update(&mut self, delta_time: f32) {
        self.counter += delta_time;
    }

    pub fn on_collision_stay(&mut self, point: Vec3) -> Option<Vec3> {
        const BETWEEN_TWO: f32 = 0.1;
        if self.counter > BETWEEN_TWO {
            self.counter = 0.0;
            return Some(point);
        }
        None
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct GoOnlineWhenTouched {
    called: bool,
}

impl GoOnlineWhenTouched {
    pub fn on_collision_enter(&mut self, is_a_player: bool) -> bool {
        is_a_player && self.go_online()
    }

    fn go_online(&mut self) -> bool {
        !std::mem::replace(&mut self.called, true)
    }

    pub fn connection_failed(&mut self) {
        self.called = false;
    }
}

#[derive(Clone, Copy, Debug)]
pub struct TeamHolder {
    pub team: i32,
}

impl Default for TeamHolder {
    fn default() -> Self {
        Self { team: 99 }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct DestructibleObject {
    pub force_threshold: f32,
    pub simple_destruction: bool,
    pub should_disable_all_rigid_bodies_on_init: bool,
}

impl Default for DestructibleObject {
    fn default() -> Self {
        Self { force_threshold: 8.0, simple_destruction: true, should_disable_all_rigid_bodies_on_init: true }
    }
}

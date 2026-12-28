use sf_physics::math::{Mat33, Vec3, vec3};
pub use sf_physics::script::{angle_degrees, direction, length};
use sf_physics::{BodyId, Push, Scene};

pub const UP: Vec3 = vec3(0.0, 1.0, 0.0);
pub const DOWN: Vec3 = vec3(0.0, -1.0, 0.0);
pub const FORWARD: Vec3 = vec3(0.0, 0.0, 1.0);
pub const RIGHT: Vec3 = vec3(1.0, 0.0, 0.0);

pub fn accelerate(scene: &mut Scene, body: BodyId, by: Vec3) {
    scene.bodies[body].shove(by, Push::Acceleration);
}

pub fn accelerate_spin(scene: &mut Scene, body: BodyId, by: Vec3) {
    scene.bodies[body].twist(by, Push::Acceleration);
}

pub fn change_velocity(scene: &mut Scene, body: BodyId, by: Vec3) {
    scene.bodies[body].shove(by, Push::Velocity);
}

pub fn position(scene: &Scene, body: BodyId) -> Vec3 {
    scene.bodies[body].pose().position
}

pub fn axes(scene: &Scene, body: BodyId) -> [Vec3; 3] {
    Mat33::from_quat(scene.bodies[body].pose().rotation).columns
}

use sf_physics::math::{Vec3, vec3};
use sf_physics::script::turn_vector;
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

pub fn turned(scene: &Scene, body: BodyId, direction: Vec3) -> Vec3 {
    turn_vector(scene.place_of_the_object(body).rotation, direction)
}

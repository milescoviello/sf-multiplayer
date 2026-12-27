use sf_physics::math::{Mat33, Vec3, vec3};
use sf_physics::{BodyId, Scene};

pub const UP: Vec3 = vec3(0.0, 1.0, 0.0);
pub const DOWN: Vec3 = vec3(0.0, -1.0, 0.0);
pub const FORWARD: Vec3 = vec3(0.0, 0.0, 1.0);

pub fn accelerate(scene: &mut Scene, body: BodyId, by: Vec3) {
    let body = &mut scene.bodies[body];
    body.push += by;
    body.sleep.disturb();
}

pub fn accelerate_spin(scene: &mut Scene, body: BodyId, by: Vec3) {
    let body = &mut scene.bodies[body];
    body.spin_push += by;
    body.sleep.disturb();
}

pub fn change_velocity(scene: &mut Scene, body: BodyId, by: Vec3) {
    let body = &mut scene.bodies[body];
    body.kick += by;
    body.sleep.disturb();
}

pub fn position(scene: &Scene, body: BodyId) -> Vec3 {
    scene.bodies[body].pose().position
}

pub fn axes(scene: &Scene, body: BodyId) -> [Vec3; 3] {
    Mat33::from_quat(scene.bodies[body].pose().rotation).columns
}

/// The game's scripts add in 64 bits and round the sum before they take the root.
pub fn length(v: Vec3) -> f32 {
    let [x, y, z] = [v.x, v.y, v.z].map(|part| f64::from(part) * f64::from(part));
    ((x + y + z) as f32).sqrt()
}

pub fn direction(v: Vec3) -> Vec3 {
    const TOO_SHORT: f32 = 1e-5;
    let length = length(v);
    if length > TOO_SHORT { v.map(|part| part / length) } else { Vec3::ZERO }
}

pub fn angle_degrees(from: Vec3, to: Vec3) -> f32 {
    let (from, to) = (direction(from), direction(to));
    let together =
        f64::from(from.x) * f64::from(to.x) + f64::from(from.y) * f64::from(to.y) + f64::from(from.z) * f64::from(to.z);
    f64::from((together as f32).clamp(-1.0, 1.0)).acos() as f32 * 57.295_78
}

//! Unity's own order of evaluation, measured on every body of the game's 120 maps: another order gives other last bits.

use crate::joint::Freedom;
use crate::math::{Mat33, Quat, Transform, Vec3, vec3};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Local {
    pub position: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

pub fn in_world(own: &Local, parents: impl IntoIterator<Item = Local>) -> Transform {
    let mut found = Transform { rotation: own.rotation, position: own.position };
    for parent in parents {
        found.position = turned(parent.rotation, found.position.multiply(parent.scale)) + parent.position;
        found.rotation = product(parent.rotation, mirrored(found.rotation, parent.scale));
    }
    Transform { rotation: pose_rotation(found.rotation), ..found }
}

/// Unity makes a rotation unit length when it hands it over, and the engine does it once more.
pub fn pose_rotation(q: Quat) -> Quat {
    q.normalized().normalized()
}

fn product(a: Quat, b: Quat) -> Quat {
    Quat {
        x: a.w * b.x + (a.x * b.w + (a.y * b.z - a.z * b.y)),
        y: a.w * b.y + (a.y * b.w + (a.z * b.x - a.x * b.z)),
        z: a.w * b.z + (a.z * b.w + (a.x * b.y - a.y * b.x)),
        w: a.w * b.w - (a.x * b.x + (a.y * b.y + a.z * b.z)),
    }
}

fn turned(q: Quat, v: Vec3) -> Vec3 {
    let (x2, y2, z2) = (q.x + q.x, q.y + q.y, q.z + q.z);
    let (xx, yy, zz) = (q.x * x2, q.y * y2, q.z * z2);
    let (xy, xz, yz) = (q.x * y2, q.x * z2, q.y * z2);
    let (wx, wy, wz) = (q.w * x2, q.w * y2, q.w * z2);
    let by_x = vec3(-(yy + zz), xy + wz, xz - wy) * v.x;
    let by_y = vec3(xy - wz, -(xx + zz), yz + wx) * v.y;
    let by_z = vec3(xz + wy, yz - wx, -(xx + yy)) * v.z;
    (v + by_x) + (by_y + by_z)
}

fn mirrored(q: Quat, scale: Vec3) -> Quat {
    let sign = scale.map(|part| if part < 0.0 { -1.0 } else { 1.0 });
    Quat { x: q.x * (sign.y * sign.z), y: q.y * (sign.x * sign.z), z: q.z * (sign.x * sign.y), w: q.w }
}

fn matrix(q: Quat) -> Mat33 {
    let (x2, y2, z2) = (q.x + q.x, q.y + q.y, q.z + q.z);
    let (xx, yy, zz) = (q.x * x2, q.y * y2, q.z * z2);
    let (xy, xz, yz) = (q.x * y2, q.x * z2, q.y * z2);
    let (wx, wy, wz) = (q.w * x2, q.w * y2, q.w * z2);
    let columns = [
        vec3(1.0 - (yy + zz), xy + wz, xz - wy),
        vec3(xy - wz, 1.0 - (xx + zz), yz + wx),
        vec3(xz + wy, yz - wx, 1.0 - (xx + yy)),
    ];
    Mat33 { columns }
}

/// Unity's lanes add the squares in two ways, so x and z can be divided by another length than y and w.
pub fn stored_rotation(q: Quat) -> Quat {
    let (xx, yy, zz, ww) = (q.x * q.x, q.y * q.y, q.z * q.z, q.w * q.w);
    let even = ((xx + yy) + (zz + ww)).sqrt();
    let odd = ((yy + zz) + (ww + xx)).sqrt();
    Quat { x: q.x / even, y: q.y / odd, z: q.z / even, w: q.w / odd }
}

pub fn place_in_body(body: &Transform, object: &Transform, center: Vec3, turned: Quat) -> Transform {
    let world = point(&matrix(object.rotation), center, object.position);
    let [x, y, z] = matrix(body.rotation).columns;
    let inverse = |axis: Vec3| {
        let away = -((axis.y * body.position.y + axis.z * body.position.z) + axis.x * body.position.x);
        ((axis.x * world.x + axis.y * world.y) + axis.z * world.z) + away
    };
    let position = vec3(inverse(x), inverse(y), inverse(z));
    let local = |axis: Vec3| vec3(sum(x.multiply(axis)), sum(y.multiply(axis)), sum(z.multiply(axis)));
    let rotation = from_axes(matrix(turned).columns.map(local)).normalized();
    Transform { rotation, position }
}

pub fn measured_scale(rotation: Quat) -> Vec3 {
    let [x, y, z] = matrix(rotation).columns.map(|axis| {
        let squared = axis.multiply(axis);
        (squared.y + squared.z) + squared.x
    });
    vec3(x, y, z)
}

pub fn radians(degrees: f32) -> f32 {
    degrees / 180.0 * std::f32::consts::PI
}

pub fn allowed_swing(freedom: Freedom, most_degrees: f32) -> Freedom {
    if freedom == Freedom::Limited && most_degrees == 0.0 { Freedom::Locked } else { freedom }
}

/// Unity goes through the world for both bodies, which costs some last bits.
pub fn joint_frames(
    body: &Transform,
    other: Option<&Transform>,
    anchor: Vec3,
    axis: Vec3,
    secondary: Vec3,
) -> [Transform; 2] {
    let x = direction(axis);
    let y = direction(secondary - x * x.dot(secondary));
    let world = [turned(body.rotation, x), turned(body.rotation, y)];
    let place = turned(body.rotation, anchor) + body.position;
    let own = held(body, place, world);
    let there = other.map_or(Transform { rotation: frame_rotation(world), position: place }, |other| {
        let kept = inverse_point(other, place);
        held(other, turned(other.rotation, kept) + other.position, world)
    });
    [own, there]
}

fn direction(v: Vec3) -> Vec3 {
    let length = v.magnitude();
    v.map(|part| part / length)
}

fn held(body: &Transform, place: Vec3, world: [Vec3; 2]) -> Transform {
    let back = body.rotation.conjugate();
    Transform { rotation: frame_rotation(world.map(|axis| turned(back, axis))), position: inverse_point(body, place) }
}

fn inverse_point(body: &Transform, place: Vec3) -> Vec3 {
    turned(body.rotation.conjugate(), place - body.position)
}

fn frame_rotation([x, y]: [Vec3; 2]) -> Quat {
    from_axes([x, y, x.cross(y)]).normalized().normalized()
}

fn from_axes([x, y, z]: [Vec3; 3]) -> Quat {
    let trace = x.x + y.y + z.z;
    if trace >= 0.0 {
        let root = (trace + 1.0).sqrt();
        let share = 0.5 / root;
        return Quat { x: (y.z - z.y) * share, y: (z.x - x.z) * share, z: (x.y - y.x) * share, w: 0.5 * root };
    }
    if x.x >= y.y && x.x >= z.z {
        let root = ((x.x - (y.y + z.z)) + 1.0).sqrt();
        let share = 0.5 / root;
        return Quat { x: 0.5 * root, y: (x.y + y.x) * share, z: (x.z + z.x) * share, w: (y.z - z.y) * share };
    }
    if y.y >= z.z {
        let root = ((y.y - (z.z + x.x)) + 1.0).sqrt();
        let share = 0.5 / root;
        return Quat { x: (y.x + x.y) * share, y: 0.5 * root, z: (z.y + y.z) * share, w: (z.x - x.z) * share };
    }
    let root = ((z.z - (x.x + y.y)) + 1.0).sqrt();
    let share = 0.5 / root;
    Quat { x: (z.x + x.z) * share, y: (z.y + y.z) * share, z: 0.5 * root, w: (x.y - y.x) * share }
}

fn sum(v: Vec3) -> f32 {
    (v.x + v.y) + v.z
}

pub fn capsule_along(axis: usize, object: Quat) -> Quat {
    let half = std::f32::consts::FRAC_1_SQRT_2;
    match axis {
        0 => object,
        1 => product(object, Quat { x: 0.0, y: 0.0, z: -half, w: half }),
        _ => product(object, Quat { x: 0.0, y: half, z: 0.0, w: half }),
    }
}

fn point(rotation: &Mat33, local: Vec3, position: Vec3) -> Vec3 {
    let [x, y, z] = rotation.columns;
    ((x * local.x + y * local.y) + z * local.z) + position
}

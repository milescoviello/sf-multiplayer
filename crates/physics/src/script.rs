//! The scripts' runtime calculates in 64 bits and rounds only what it stores or passes on.

use crate::math::{Quat, Vec3, vec3};

pub const TO_DEGREES: f32 = 57.295_78;

fn wide(v: Vec3) -> [f64; 3] {
    [v.x, v.y, v.z].map(f64::from)
}

fn narrow([x, y, z]: [f64; 3]) -> Vec3 {
    vec3(x as f32, y as f32, z as f32)
}

pub fn lerp(from: f32, to: f32, share: f32) -> f32 {
    let (from, to) = (f64::from(from), f64::from(to));
    (from + (to - from) * f64::from(share.clamp(0.0, 1.0))) as f32
}

pub fn power(base: f32, exponent: f32) -> f32 {
    f64::from(base).powf(f64::from(exponent)) as f32
}

pub fn cos(radians: f32) -> f32 {
    f64::from(radians).cos() as f32
}

pub fn dot(a: Vec3, b: Vec3) -> f32 {
    let ([ax, ay, az], [bx, by, bz]) = (wide(a), wide(b));
    (ax * bx + ay * by + az * bz) as f32
}

pub fn cross(a: Vec3, b: Vec3) -> Vec3 {
    let ([ax, ay, az], [bx, by, bz]) = (wide(a), wide(b));
    narrow([ay * bz - az * by, az * bx - ax * bz, ax * by - ay * bx])
}

pub fn length(v: Vec3) -> f32 {
    dot(v, v).sqrt()
}

pub fn distance(a: Vec3, b: Vec3) -> f32 {
    length(a - b)
}

pub fn direction(v: Vec3) -> Vec3 {
    const TOO_SHORT: f32 = 1e-5;
    let length = length(v);
    if length > TOO_SHORT { v.map(|part| part / length) } else { Vec3::ZERO }
}

pub fn angle_degrees(from: Vec3, to: Vec3) -> f32 {
    let along = dot(direction(from), direction(to)).clamp(-1.0, 1.0);
    f64::from(along).acos() as f32 * TO_DEGREES
}

pub fn lerp_vector(from: Vec3, to: Vec3, share: f32) -> Vec3 {
    vec3(lerp(from.x, to.x, share), lerp(from.y, to.y, share), lerp(from.z, to.z, share))
}

pub fn reflect(v: Vec3, normal: Vec3) -> Vec3 {
    normal * (-2.0 * dot(normal, v)) + v
}

pub fn turn_turn(a: Quat, b: Quat) -> Quat {
    let [ax, ay, az, aw] = [a.x, a.y, a.z, a.w].map(f64::from);
    let [bx, by, bz, bw] = [b.x, b.y, b.z, b.w].map(f64::from);
    Quat {
        x: (aw * bx + ax * bw + ay * bz - az * by) as f32,
        y: (aw * by + ay * bw + az * bx - ax * bz) as f32,
        z: (aw * bz + az * bw + ax * by - ay * bx) as f32,
        w: (aw * bw - ax * bx - ay * by - az * bz) as f32,
    }
}

pub fn turn_vector(q: Quat, v: Vec3) -> Vec3 {
    let (x2, y2, z2) = (q.x * 2.0, q.y * 2.0, q.z * 2.0);
    let (xx, yy, zz) = (q.x * x2, q.y * y2, q.z * z2);
    let (xy, xz, yz) = (q.x * y2, q.x * z2, q.y * z2);
    let (wx, wy, wz) = (q.w * x2, q.w * y2, q.w * z2);
    let [xx, yy, zz, xy, xz, yz, wx, wy, wz] = [xx, yy, zz, xy, xz, yz, wx, wy, wz].map(f64::from);
    let [x, y, z] = wide(v);
    narrow([
        (1.0 - (yy + zz)) * x + (xy - wz) * y + (xz + wy) * z,
        (xy + wz) * x + (1.0 - (xx + zz)) * y + (yz - wx) * z,
        (xz - wy) * x + (yz + wx) * y + (1.0 - (xx + yy)) * z,
    ])
}

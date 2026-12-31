use crate::math::{Mat33, Quat, Vec3, vec3};
use crate::script::{TO_DEGREES, turn_turn};
use crate::trig::{arc_sine, cosine, sine};
use crate::unity::{product, stored_rotation};

const TO_RADIANS: f32 = 0.017_453_292;
const SHORTEST: f32 = 1e-5;
const FORWARD: Vec3 = vec3(0.0, 0.0, 1.0);

fn squares(v: Vec3) -> f32 {
    (v.x * v.x + v.y * v.y) + v.z * v.z
}

fn across(a: Vec3, b: Vec3) -> Vec3 {
    vec3(a.y * b.z - a.z * b.y, a.z * b.x - a.x * b.z, a.x * b.y - a.y * b.x)
}

fn divided(q: Quat, length: f32) -> Quat {
    Quat { x: q.x / length, y: q.y / length, z: q.z / length, w: q.w / length }
}

fn length(q: Quat) -> f32 {
    (((q.x * q.x + q.y * q.y) + q.z * q.z) + q.w * q.w).sqrt()
}

pub fn between(from: Quat, to: Quat, share: f32) -> Quat {
    let along = ((to.x * from.x + to.y * from.y) + to.z * from.z) + to.w * from.w;
    let to = if along < 0.0 { to * -1.0 } else { to };
    let part = |from: f32, to: f32| (to - from) * share + from;
    let found = Quat { x: part(from.x, to.x), y: part(from.y, to.y), z: part(from.z, to.z), w: part(from.w, to.w) };
    divided(found, length(found))
}

pub fn from_euler_degrees(degrees: [f32; 3]) -> Quat {
    let [x, y, z] = degrees.map(|part| part * TO_RADIANS * 0.5).map(|half| (sine(half), cosine(half)));
    let x = Quat { x: x.0, y: 0.0, z: 0.0, w: x.1 };
    let y = Quat { x: 0.0, y: y.0, z: 0.0, w: y.1 };
    let z = Quat { x: 0.0, y: 0.0, z: z.0, w: z.1 };
    product(product(y, x), z)
}

pub fn rotate_in_the_world(rotation: Quat, degrees: [f32; 3]) -> Quat {
    let turn = turn_turn(turn_turn(rotation.conjugate(), from_euler_degrees(degrees)), rotation);
    stored_rotation(turn_turn(rotation, turn))
}

pub fn about_an_axis(axis: Vec3, degrees: f32) -> Quat {
    const NO_AXIS: f32 = 1e-6;
    let long = squares(axis).sqrt();
    if long <= NO_AXIS {
        return Quat::IDENTITY;
    }
    let half = degrees * TO_RADIANS * 0.5;
    let share = sine(half) / long;
    Quat { x: share * axis.x, y: share * axis.y, z: share * axis.z, w: cosine(half) }
}

pub fn euler_degrees(q: Quat) -> Vec3 {
    const NEARLY_UPRIGHT: f32 = 0.499_999;
    const A_BIT_BELOW: f32 = -0.005_729_578;
    let long = length(q);
    let Quat { x, y, z, w } = if long < SHORTEST { Quat::IDENTITY } else { divided(q, long) };
    let arc_tangent = |across: f32, along: f32| f64::from(across).atan2(f64::from(along)) as f32;
    let (upright, sideways) = (y * z - w * x, w * z + x * y);
    let turned = if upright.abs() < NEARLY_UPRIGHT {
        let around = arc_tangent((w * y + x * z) * 2.0, ((z * z - x * x) - y * y) + w * w);
        vec3(0.0, around, arc_tangent(sideways * 2.0, ((y * y - z * z) - x * x) + w * w))
    } else {
        let (a, b, c) = (x * y - w * z, w * x - y * z, y * z + w * x);
        vec3(0.0, arc_tangent(a * b + c * sideways, c * b - a * sideways), 0.0)
    };
    let tilt = -arc_sine((upright * 2.0).clamp(-1.0, 1.0));
    vec3(tilt, turned.y, turned.z).map(|part| {
        let degrees = part * TO_DEGREES;
        if degrees < A_BIT_BELOW {
            degrees + 360.0
        } else if degrees > 360.0 + A_BIT_BELOW {
            degrees - 360.0
        } else {
            degrees
        }
    })
}

pub fn of_matrix(m: &Mat33) -> Quat {
    let at = |column: usize, row: usize| m.columns[column].to_array()[row];
    let trace = (at(0, 0) + at(1, 1)) + at(2, 2);
    let found = if trace > 0.0 {
        let root = (trace + 1.0).sqrt();
        let share = 0.5 / root;
        let part = |a: usize, b: usize| (at(a, b) - at(b, a)) * share;
        Quat { x: part(1, 2), y: part(2, 0), z: part(0, 1), w: root * 0.5 }
    } else {
        let mut i = usize::from(at(1, 1) > at(0, 0));
        if at(2, 2) > at(i, i) {
            i = 2;
        }
        let (j, k) = ((i + 1) % 3, (i + 2) % 3);
        let root = (((at(i, i) - at(j, j)) - at(k, k)) + 1.0).sqrt();
        let share = 0.5 / root;
        let mut parts = [0.0; 3];
        parts[i] = root * 0.5;
        parts[j] = (at(i, j) + at(j, i)) * share;
        parts[k] = (at(i, k) + at(k, i)) * share;
        Quat { x: parts[0], y: parts[1], z: parts[2], w: (at(j, k) - at(k, j)) * share }
    };
    divided(found, length(found))
}

fn looking(toward: Vec3, up: Vec3) -> Option<Mat33> {
    const NOT_SQUARE: f32 = 1e-6;
    let long = squares(toward).sqrt();
    if long < SHORTEST {
        return None;
    }
    let z = toward.map(|part| part / long);
    let x = across(up, z);
    let long = squares(x).sqrt();
    if long < SHORTEST {
        return None;
    }
    let x = x.map(|part| part / long);
    let y = across(z, x);
    ((squares(y) - 1.0).abs() <= NOT_SQUARE).then_some(Mat33 { columns: [x, y, z] })
}

fn from_to(from: Vec3, to: Vec3) -> Mat33 {
    const ALIKE: f64 = f64::from_bits(0x3fef_fffd_e721_0c00);
    let along = (from.x * to.x + from.y * to.y) + from.z * to.z;
    if f64::from(along) > ALIKE {
        return Mat33::from_quat(Quat::IDENTITY);
    }
    if f64::from(along) < -ALIKE {
        return half_turn(from);
    }
    let axis = across(from, to);
    let share = (1.0 - along) / squares(axis);
    let (by_x, by_z) = (share * axis.x, share * axis.z);
    let (xy, xz, yz) = (axis.y * by_x, axis.z * by_x, axis.y * by_z);
    Mat33 {
        columns: [
            vec3(along + by_x * axis.x, xy + axis.z, xz - axis.y),
            vec3(xy - axis.z, along + (share * axis.y) * axis.y, yz + axis.x),
            vec3(xz + axis.y, yz - axis.x, along + by_z * axis.z),
        ],
    }
}

fn half_turn(from: Vec3) -> Mat33 {
    const TOO_SHORT: f32 = 1e-6;
    let mut left = vec3(0.0, from.z, -from.y);
    if squares(left) < TOO_SHORT {
        left = vec3(-from.z, 0.0, from.x);
    }
    let left = left * (1.0 / squares(left).sqrt());
    let up = across(left, from);
    let part = |a: usize, b: usize| {
        let of = |v: Vec3| v.to_array()[a] * v.to_array()[b];
        (of(up) - of(from)) - of(left)
    };
    Mat33 { columns: [0, 1, 2].map(|column| vec3(part(column, 0), part(column, 1), part(column, 2))) }
}

pub fn look_with_up(toward: Vec3, up: Vec3) -> Quat {
    if let Some(matrix) = looking(toward, up) {
        return of_matrix(&matrix);
    }
    let long = squares(toward).sqrt();
    if long > SHORTEST { of_matrix(&from_to(FORWARD, toward.map(|part| part / long))) } else { Quat::IDENTITY }
}

pub fn look_along(toward: Vec3) -> Quat {
    look_with_up(toward, vec3(0.0, 1.0, 0.0))
}

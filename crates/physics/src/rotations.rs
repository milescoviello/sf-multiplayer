use crate::math::{Mat33, Quat, Vec3, vec3};
use crate::script::TO_DEGREES;
use crate::trig::{arc_cosine, arc_sine, cosine, sine};
use crate::unity::product;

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

pub fn from_euler_degrees(degrees: [f32; 3]) -> Quat {
    let [x, y, z] = degrees.map(|part| part * TO_RADIANS * 0.5).map(|half| (sine(half), cosine(half)));
    let x = Quat { x: x.0, y: 0.0, z: 0.0, w: x.1 };
    let y = Quat { x: 0.0, y: y.0, z: 0.0, w: y.1 };
    let z = Quat { x: 0.0, y: 0.0, z: z.0, w: z.1 };
    product(product(y, x), z)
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

fn of_matrix(m: &Mat33) -> Quat {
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

pub fn around(axis: Vec3, degrees: f32) -> Quat {
    const TOO_SHORT: f32 = 1e-6;
    let radians = degrees / 360.0 * 2.0 * std::f32::consts::PI;
    let long = squares(axis).sqrt();
    if long <= TOO_SHORT {
        return Quat::IDENTITY;
    }
    let share = sine(radians * 0.5) / long;
    Quat { x: axis.x * share, y: share * axis.y, z: share * axis.z, w: cosine(radians * 0.5) }
}

fn along(a: Quat, b: Quat) -> f32 {
    ((a.x * b.x + a.y * b.y) + a.z * b.z) + a.w * b.w
}

fn each(a: Quat, b: Quat, mix: impl Fn(f32, f32) -> f32) -> Quat {
    Quat { x: mix(a.x, b.x), y: mix(a.y, b.y), z: mix(a.z, b.z), w: mix(a.w, b.w) }
}

pub fn lerp(from: Quat, to: Quat, share: f32) -> Quat {
    let share = share.clamp(0.0, 1.0);
    let sign = if along(from, to) < 0.0 { -1.0 } else { 1.0 };
    let mixed = each(from, to, |a, b| (sign * b - a) * share + a);
    divided(mixed, length(mixed))
}

pub fn slerp(from: Quat, to: Quat, share: f32) -> Quat {
    const NEARLY_ALIKE: f32 = 0.95;
    let share = share.clamp(0.0, 1.0);
    let alike = along(from, to);
    let sign = if alike < 0.0 { -1.0 } else { 1.0 };
    if alike.abs() >= NEARLY_ALIKE {
        return lerp(from, to, share);
    }
    let angle = arc_cosine(alike.abs());
    let whole = 1.0 / sine(angle);
    let (ahead, behind) = (sine(angle * share), sine((1.0 - share) * angle));
    each(from, to, |a, b| (a * behind + sign * b * ahead) * whole)
}

fn moved_toward(from: Vec3, to: Vec3, most: f32) -> Vec3 {
    let way = to - from;
    let squared = squares(way);
    if squared <= most * most {
        return to;
    }
    let long = squared.sqrt();
    if long > SHORTEST { from + way.map(|part| part / long) * most } else { from }
}

fn axis_matrix(axis: Vec3, radians: f32) -> Mat33 {
    let (sin, cos) = (sine(radians), cosine(radians));
    let rest = 1.0 - cos;
    let (xy, xz, yz) = (rest * (axis.y * axis.x), rest * (axis.z * axis.x), rest * (axis.z * axis.y));
    let by = axis * sin;
    Mat33 {
        columns: [
            vec3(axis.x * axis.x * rest + cos, xy + by.z, xz - by.y),
            vec3(xy - by.z, axis.y * axis.y * rest + cos, yz + by.x),
            vec3(xz + by.y, yz - by.x, axis.z * axis.z * rest + cos),
        ],
    }
}

fn any_across(v: Vec3) -> Vec3 {
    if v.z.abs() > std::f32::consts::FRAC_1_SQRT_2 {
        let share = 1.0 / (v.y * v.y + v.z * v.z).sqrt();
        vec3(0.0, -(v.z * share), share * v.y)
    } else {
        let share = 1.0 / (v.x * v.x + v.y * v.y).sqrt();
        vec3(-(share * v.y), v.x * share, 0.0)
    }
}

pub fn turned_toward(from: Vec3, to: Vec3, most_radians: f32, most_longer: f32) -> Vec3 {
    const ALIKE: f32 = 0.999_99;
    let (long, goal) = (squares(from).sqrt(), squares(to).sqrt());
    if long <= SHORTEST || goal <= SHORTEST {
        return moved_toward(from, to, most_longer);
    }
    let (a, b) = (from.map(|part| part / long), to.map(|part| part / goal));
    let alike = (a.x * b.x + a.y * b.y) + a.z * b.z;
    if alike > ALIKE {
        return moved_toward(from, to, most_longer);
    }
    let turn = if alike < -ALIKE {
        axis_matrix(any_across(a), most_radians)
    } else {
        let axis = across(a, b);
        let around = squares(axis).sqrt();
        axis_matrix(axis.map(|part| part / around), most_radians.min(arc_cosine(alike)))
    };
    let far = goal - long;
    let far = if far > 0.0 { long + far.min(most_longer) } else { long - (-far).min(most_longer) };
    turn.transform(a) * far
}

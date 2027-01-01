use crate::joint::{Frames, Freedom, Give, Joint};
use crate::math::{Quat, Vec3, vec3};
use crate::rows::{Drawn, Row};
use crate::trig::tangent;

const CLOSE: f32 = 1e-6;
/// Unity lets a limit that doesn't bounce act this early, for degrees and for lengths alike.
const PAD: f32 = 0.2;

pub fn turning(joint: &Joint, frames: &Frames, rows: &mut Drawn) {
    let (swing, twist) = swing_and_twist(frames.b_in_a.rotation);
    let (y_is_limited, z_is_limited) = (joint.swing[0] == Freedom::Limited, joint.swing[1] == Freedom::Limited);
    let ([y, z], give) = (joint.swing_limits, joint.swing_give);
    if y_is_limited && z_is_limited {
        let cone = Cone { most: [tangent(z / 4.0), tangent(y / 4.0)], pad: pad(give, PAD / 4.0) };
        if let Some((axis, error)) = cone.limit(swing) {
            rows.limit(Row::turning(frames.a.rotation.rotate(axis), error).limit(give));
        }
    } else if y_is_limited || z_is_limited {
        let (side, most, sine) = if y_is_limited { (0, y, swing.y) } else { (1, z, swing.z) };
        let axis = frames.axes_a[side + 1];
        if joint.swing[1 - side] == Freedom::Locked {
            let most = tangent(most / 4.0);
            pair(tangent_of_half(sine, swing.w), [-most, most], 4.0, axis, give, rows);
        } else {
            let (free, twist_axis) = (frames.axes_a[2 - side], frames.axes_b[0]);
            let toward = free.dot(twist_axis);
            let (sine, axis) =
                if side == 0 { (-toward, free.cross(twist_axis)) } else { (toward, -free.cross(twist_axis)) };
            let most = tangent(most / 2.0);
            pair(tangent_from_sine(sine), [-most, most], 2.0, axis, give, rows);
        }
    }
    if joint.twist == Freedom::Limited {
        let [low, high] = joint.twist_limits;
        let limits = [tangent(low / 4.0), tangent(high / 4.0)];
        pair(tangent_of_half(twist.x, twist.w), limits, 4.0, frames.axes_b[0], joint.twist_give, rows);
    }
}

fn pad(give: Give, angle: f32) -> f32 {
    if give.is_soft() { 0.0 } else { tangent(angle) }
}

fn pair(angle: f32, [low, high]: [f32; 2], share: f32, axis: Vec3, give: Give, rows: &mut Drawn) {
    let pad = pad(give, PAD / share);
    if angle < low + pad {
        rows.limit(Row::turning(-axis, -(low - angle) * share).limit(give));
    }
    if angle > high - pad {
        rows.limit(Row::turning(axis, (high - angle) * share).limit(give));
    }
}

pub fn moving(joint: &Joint, frames: &Frames, arms: [Vec3; 2], rows: &mut Drawn) {
    let offset = frames.b_in_a.position;
    let limited = |axis: &usize| joint.linear[*axis] == Freedom::Limited;
    let parts = [offset.x, offset.y, offset.z];
    let away = (0..3).filter(limited).fold(Vec3::ZERO, |away, axis| away + frames.axes_a[axis] * parts[axis]);
    let distance = away.magnitude();
    let give = joint.linear_give;
    let pad = if give.is_soft() { 0.0 } else { PAD };
    if (0..3).any(|axis| limited(&axis)) && distance > CLOSE && distance + pad > joint.linear_limit {
        rows.limit(Row::moving(away * (1.0 / distance), arms, joint.linear_limit - distance).limit(give));
    }
}

fn swing_and_twist(q: Quat) -> (Quat, Quat) {
    let twist = if q.x == 0.0 { Quat::IDENTITY } else { Quat { x: q.x, y: 0.0, z: 0.0, w: q.w }.normalized() };
    (q * twist.conjugate(), twist)
}

fn tangent_of_half(sine: f32, cosine: f32) -> f32 {
    sine / (1.0 + cosine)
}

fn tangent_from_sine(sine: f32) -> f32 {
    tangent_of_half(sine, (1.0 - sine * sine).max(0.0).sqrt())
}

struct Cone {
    most: [f32; 2],
    pad: f32,
}

impl Cone {
    fn limit(&self, swing: Quat) -> Option<(Vec3, f32)> {
        // The game divides one tangent and multiplies the other by the reciprocal, which is off by a bit now and then.
        let place = [tangent_of_half(swing.z, swing.w), -swing.y * (1.0 / (1.0 + swing.w))];
        let padded = place.map(|part| (part.abs() + self.pad) / (1.0 - part.abs() * self.pad));
        let square = |value: f32| value * value;
        if square(padded[0] / self.most[0]) + square(padded[1] / self.most[1]) <= 1.0 {
            return None;
        }
        let edge = nearest_on_ellipse(place, self.most);
        let normal = [edge[0] / square(self.most[0]), edge[1] / square(self.most[1])];
        let (r, d) = (vec3(0.0, -edge[1], edge[0]), vec3(0.0, -normal[1], normal[0]));
        let squared = r.dot(r);
        let (a, b) = (1.0 - squared, 1.0 / (1.0 + squared));
        let b_squared = b * b;
        let first = 2.0 * a * b_squared;
        let second = vec3(a, 2.0 * r.z, -2.0 * r.y);
        let line = second * first - vec3(1.0, 0.0, 0.0);
        let along = r.dot(d);
        let first_rate = -4.0 * along * (3.0 - squared) * b_squared * b;
        let second_rate = vec3(-2.0 * along, 2.0 * d.z, -2.0 * d.y);
        let normal = second_rate * first + second * first_rate;
        let axis = line.cross(normal) * (1.0 / normal.magnitude());
        let (x2, w2) = (swing.x * 2.0, swing.w * 2.0);
        let twist_axis =
            vec3((swing.w * w2) - 1.0 + swing.x * x2, (swing.z * w2) + swing.y * x2, (-swing.y * w2) + swing.z * x2);
        Some((axis, line.cross(axis).dot(twist_axis)))
    }
}

fn nearest_on_ellipse(point: [f32; 2], radii: [f32; 2]) -> [f32; 2] {
    const MOST_ROUNDS: usize = 20;
    const CLOSE_ENOUGH: f32 = 1e-4;
    let signed = |value: f32, like: f32| if like > 0.0 { value } else { -value };
    let q = point.map(f32::abs);
    let short = usize::from(radii[0] >= radii[1]);
    if q[short] < CLOSE {
        let mut found = [0.0; 2];
        found[1 - short] = signed(radii[1 - short], point[1 - short]);
        return found;
    }
    let squared = [radii[0] * radii[0], radii[1] * radii[1]];
    let scaled = [radii[0] * q[0], radii[1] * q[1]];
    let mut t = (scaled[0] - squared[0]).max(scaled[1] - squared[1]);
    let mut inverse = [0.0; 2];
    for _ in 0..MOST_ROUNDS {
        inverse = [1.0 / (t + squared[0]), 1.0 / (t + squared[1])];
        let part = [scaled[0] * inverse[0], scaled[1] * inverse[1]];
        let value = [part[0] * part[0], part[1] * part[1]];
        let off = value[0] + value[1] - 1.0;
        if off < CLOSE_ENOUGH {
            break;
        }
        let slope = -2.0 * (value[0] * inverse[0] + value[1] * inverse[1]);
        t -= off / slope;
    }
    let found = [squared[0] * q[0] * inverse[0], squared[1] * q[1] * inverse[1]];
    [signed(found[0], point[0]), signed(found[1], point[1])]
}

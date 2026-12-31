use sf_physics::math::Vec3;
use sf_physics::script::dot;

pub fn equals(one: f32, other: f32) -> bool {
    one.partial_cmp(&other) == Some(std::cmp::Ordering::Equal)
}

fn repeat(value: f64, length: f64) -> f64 {
    value - (value / length).floor() * length
}

pub fn ping_pong(value: f32, length: f32) -> f32 {
    let (value, length) = (f64::from(value), f64::from(length));
    (length - (repeat(value, length * 2.0) - length).abs()) as f32
}

pub fn smooth_step(from: f32, to: f32, share: f32) -> f32 {
    let [from, to, share] = [from, to, share.clamp(0.0, 1.0)].map(f64::from);
    let eased = f64::from((-2.0 * share * share * share + 3.0 * share * share) as f32);
    (to * eased + from * (1.0 - eased)) as f32
}

pub fn smooth_damp(current: Vec3, target: Vec3, velocity: &mut Vec3, smooth_time: f32, delta_time: f32) -> Vec3 {
    let smooth_time = if 0.0001 > smooth_time { 0.0001 } else { smooth_time };
    let pull = 2.0 / smooth_time;
    let share = f64::from(pull * delta_time);
    let square = f64::from(0.48_f32) * share * share;
    let cube = f64::from(0.235_f32) * share * share * share;
    let left = (1.0 / (1.0 + share + square + cube)) as f32;
    let away = current - target;
    let from = current - away;
    let moved = (*velocity + away * pull) * delta_time;
    *velocity = (*velocity - moved * pull) * left;
    let next = from + (away + moved) * left;
    if dot(target - current, next - target) > 0.0 {
        *velocity = Vec3::ZERO.map(|part| part / delta_time);
        return target;
    }
    next
}

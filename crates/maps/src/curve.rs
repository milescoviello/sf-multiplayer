use crate::model::Curve;

const SHORTEST: f32 = 1e-4;

pub fn evaluate(curve: &Curve, time: f32) -> f32 {
    let keys = &curve.keys;
    let (Some(first), Some(last)) = (keys.first(), keys.last()) else { return 0.0 };
    if time <= first.time {
        return first.value;
    }
    if time >= last.time {
        return last.value;
    }
    let next = keys.partition_point(|key| key.time <= time).max(1);
    let (from, to) = (&keys[next - 1], &keys[next]);
    if !from.slope_out.is_finite() || !to.slope_in.is_finite() {
        return from.value;
    }
    let length = (to.time - from.time).max(SHORTEST);
    let share = 1.0 / (length * length);
    let rise = to.value - from.value;
    let (leaves, arrives) = (from.slope_out * length, to.slope_in * length);
    let cubic = ((((arrives + leaves) - rise) - rise) * share) / length;
    let square = (((((rise + rise) + rise) - leaves) - leaves) - arrives) * share;
    let t = time - from.time;
    ((cubic * t + square) * t + from.slope_out) * t + from.value
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::model::Key;

    #[test]
    fn curves_ease_between_keys_and_hold_past_the_ends() {
        let key = |time, value, slope| Key { time, value, slope_in: slope, slope_out: slope };
        let ease = Curve { keys: vec![key(0.0, 0.0, 0.0), key(2.0, 10.0, 0.0)] };
        assert_eq!([-1.0, 0.0, 1.0, 2.0, 3.0].map(|time| evaluate(&ease, time)), [0.0, 0.0, 5.0, 10.0, 10.0]);
        assert!((evaluate(&ease, 0.5) - 1.5625).abs() < 1e-5);
        let line = Curve { keys: vec![key(0.0, 0.0, 1.0), key(1.0, 1.0, 1.0)] };
        assert!((evaluate(&line, 0.3) - 0.3).abs() < 1e-6);
        assert_eq!(evaluate(&Curve::default(), 1.0), 0.0);
        assert!(evaluate(&line, f32::NAN).is_nan());
    }
}

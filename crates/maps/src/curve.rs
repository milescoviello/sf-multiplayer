use crate::model::Curve;

pub fn evaluate(curve: &Curve, time: f32) -> f32 {
    let keys = &curve.keys;
    let (Some(first), Some(last)) = (keys.first(), keys.last()) else { return 0.0 };
    if time <= first.time {
        return first.value;
    }
    if time >= last.time {
        return last.value;
    }
    let next = keys.partition_point(|key| key.time <= time);
    let (from, to) = (&keys[next - 1], &keys[next]);
    let length = to.time - from.time;
    if !from.slope_out.is_finite() || !to.slope_in.is_finite() {
        return from.value;
    }
    let t = (time - from.time) / length;
    let (t2, t3) = (t * t, t * t * t);
    (2.0 * t3 - 3.0 * t2 + 1.0) * from.value
        + (t3 - 2.0 * t2 + t) * length * from.slope_out
        + (3.0 * t2 - 2.0 * t3) * to.value
        + (t3 - t2) * length * to.slope_in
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
    }
}

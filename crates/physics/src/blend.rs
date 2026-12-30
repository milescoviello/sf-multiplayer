use crate::math::{Quat, Vec3};
use crate::sse::reciprocal_root_estimate;

pub type Parts<T> = [Option<(T, f32)>; 2];

fn alone<T: Copy>(parts: Parts<T>, usual: T) -> Option<T> {
    match parts {
        [None, None] => Some(usual),
        [Some((value, weight)), None] if weight >= 1.0 => Some(value),
        _ => None,
    }
}

fn filled_up<T: Copy>(parts: Parts<T>, usual: T) -> impl Iterator<Item = (T, f32)> {
    let weight = parts.iter().flatten().fold(0.0, |sum, (_, weight)| sum + weight);
    parts.into_iter().flatten().chain((weight < 1.0).then_some((usual, 1.0 - weight)))
}

pub fn blended(parts: Parts<Vec3>, usual: Vec3) -> Vec3 {
    alone(parts, usual)
        .unwrap_or_else(|| filled_up(parts, usual).fold(Vec3::ZERO, |sum, (value, weight)| value * weight + sum))
}

pub fn blended_rotation(parts: Parts<Quat>, usual: Quat) -> Quat {
    let nothing = Quat { x: 0.0, y: 0.0, z: 0.0, w: 0.0 };
    let sum = |sum: Quat, (value, weight): (Quat, f32)| {
        let part = value * weight;
        let [even, odd] = dot_in_lanes(part, sum).map(|side| 1.0_f32.copysign(side));
        Quat { x: even * part.x, y: odd * part.y, z: even * part.z, w: odd * part.w } + sum
    };
    alone(parts, usual).unwrap_or_else(|| normalized(filled_up(parts, usual).fold(nothing, sum)))
}

fn dot_in_lanes(a: Quat, b: Quat) -> [f32; 2] {
    let (xx, yy, zz, ww) = (a.x * b.x, a.y * b.y, a.z * b.z, a.w * b.w);
    [(zz + ww) + (xx + yy), (ww + xx) + (yy + zz)]
}

fn normalized(q: Quat) -> Quat {
    const BELOW_ONE: f32 = f32::from_bits(0x3f7f_fffd);
    const ABOVE_THREE: f32 = f32::from_bits(0x4040_0001);
    let [even, odd] = dot_in_lanes(q, q).map(|square| {
        let estimate = (BELOW_ONE * reciprocal_root_estimate(square)).min(f32::MAX);
        (ABOVE_THREE - estimate * square * estimate) * (0.5 * estimate)
    });
    Quat { x: even * q.x, y: odd * q.y, z: even * q.z, w: odd * q.w }
}

#[cfg(test)]
mod tests {
    use super::blended_rotation;
    use crate::math::{Quat, vec3};
    use crate::unity::{from_animated_degrees, stored_rotation};

    #[test]
    fn a_fade_between_two_turns_has_the_bits_of_the_engine() {
        let recorded = [
            (0x4343_0007, 0x4342_c3f0, 0x3d88_8889, [0x3f7d_d07e, 0xbe05_855f]),
            (0x4343_0007, 0x433c_568c, 0x3f08_8889, [0x3f7e_b94a, 0xbdcc_3de2]),
            (0x43d8_3bb7, 0x43d8_8000, 0x3d88_8865, [0xbf17_6105, 0xbf4e_7274]),
            (0x43db_0fa5, 0x43d8_8000, 0x3f08_8884, [0xbf1c_88a9, 0xbf4a_9103]),
            (0x43d8_8000, 0x43d8_8000, 0x3f7f_fffb, [0xbf18_464d, 0xbf4d_c993]),
        ];
        for (from, to, share, wanted) in recorded {
            let turned = |degrees| from_animated_degrees(vec3(0.0, 0.0, f32::from_bits(degrees)));
            let share = f32::from_bits(share);
            let parts = [Some((turned(from), 1.0 - share)), Some((turned(to), share))];
            let Quat { z, w, .. } = stored_rotation(blended_rotation(parts, Quat::IDENTITY));
            assert_eq!([z, w].map(f32::to_bits), wanted, "{share} from {from:x} to {to:x}");
        }
    }
}

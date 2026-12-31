use glam::Vec3;
use sf_maps::UnityRandom;
use sf_maps::draw::Noise;

const PLACES: usize = 256;

const PERMUTATION: [u8; PLACES] = [
    151, 160, 137, 91, 90, 15, 131, 13, 201, 95, 96, 53, 194, 233, 7, 225, 140, 36, 103, 30, 69, 142, 8, 99, 37, 240,
    21, 10, 23, 190, 6, 148, 247, 120, 234, 75, 0, 26, 197, 62, 94, 252, 219, 203, 117, 35, 11, 32, 57, 177, 33, 88,
    237, 149, 56, 87, 174, 20, 125, 136, 171, 168, 68, 175, 74, 165, 71, 134, 139, 48, 27, 166, 77, 146, 158, 231, 83,
    111, 229, 122, 60, 211, 133, 230, 220, 105, 92, 41, 55, 46, 245, 40, 244, 102, 143, 54, 65, 25, 63, 161, 1, 216,
    80, 73, 209, 76, 132, 187, 208, 89, 18, 169, 200, 196, 135, 130, 116, 188, 159, 86, 164, 100, 109, 198, 173, 186,
    3, 64, 52, 217, 226, 250, 124, 123, 5, 202, 38, 147, 118, 126, 255, 82, 85, 212, 207, 206, 59, 227, 47, 16, 58, 17,
    182, 189, 28, 42, 223, 183, 170, 213, 119, 248, 152, 2, 44, 154, 163, 70, 221, 153, 101, 155, 167, 43, 172, 9, 129,
    22, 39, 253, 19, 98, 108, 110, 79, 113, 224, 232, 178, 185, 112, 104, 218, 246, 97, 228, 251, 34, 242, 193, 238,
    210, 144, 12, 191, 179, 162, 241, 81, 51, 145, 235, 249, 14, 239, 107, 49, 192, 214, 31, 181, 199, 106, 157, 184,
    84, 204, 176, 115, 121, 50, 45, 127, 4, 150, 254, 138, 236, 205, 93, 222, 114, 67, 29, 24, 72, 243, 141, 128, 195,
    78, 66, 215, 61, 156, 180,
];

const SLOPES: [Vec3; 16] = [
    Vec3::new(1.0, 1.0, 0.0),
    Vec3::new(-1.0, 1.0, 0.0),
    Vec3::new(1.0, -1.0, 0.0),
    Vec3::new(-1.0, -1.0, 0.0),
    Vec3::new(1.0, 0.0, 1.0),
    Vec3::new(-1.0, 0.0, 1.0),
    Vec3::new(1.0, 0.0, -1.0),
    Vec3::new(-1.0, 0.0, -1.0),
    Vec3::new(0.0, 1.0, 1.0),
    Vec3::new(0.0, -1.0, 1.0),
    Vec3::new(0.0, 1.0, -1.0),
    Vec3::new(0.0, -1.0, -1.0),
    Vec3::new(1.0, 1.0, 0.0),
    Vec3::new(-1.0, 1.0, 0.0),
    Vec3::new(0.0, -1.0, 1.0),
    Vec3::new(0.0, -1.0, -1.0),
];

fn mixed(place: usize) -> usize {
    PERMUTATION[place % PLACES].into()
}

fn smooth(share: f32) -> f32 {
    ((share * 6.0 - 15.0) * share + 10.0) * (share * share * share)
}

fn slope_of_smooth(share: f32) -> f32 {
    ((share - 2.0) * share + 1.0) * (share * 30.0 * share)
}

/// The engine adds in this order, and another one moves the last bits.
fn slopes(at: Vec3, frequency: f32) -> [f32; 2] {
    let at = at * frequency;
    let low = at.floor();
    let near = at - low;
    let far = near - 1.0;
    let [x, y, z] = low.to_array().map(|part| (part as i32 & 255) as usize);
    let (left, right) = (mixed(x), mixed(x + 1));
    let rows = [mixed(left + y), mixed(right + y), mixed(left + y + 1), mixed(right + y + 1)];
    let corner = |corner: usize| SLOPES[mixed(rows[corner & 3] + z + (corner >> 2)) & 15];
    let own: [Vec3; 8] = std::array::from_fn(corner);
    let height = |corner: usize| {
        let away = |axis: usize| if corner >> axis & 1 == 1 { far[axis] } else { near[axis] };
        own[corner].x * away(0) + own[corner].y * away(1) + own[corner].z * away(2)
    };
    let heights: [f32; 8] = std::array::from_fn(height);
    let share = near.to_array().map(smooth);
    let [left_low, right_low, left_high, right_high, left_back, right_back, high_back, all_back] = heights;
    let across = right_high - left_high - right_low + left_low;
    let whole = all_back - high_back - right_back + left_back - right_high + left_high + right_low - left_low;
    std::array::from_fn(|axis| {
        let own = own.map(|slope| slope[axis]);
        let front = (own[0] + share[0] * (own[1] - own[0]))
            + ((own[2] - own[0]) + share[0] * (own[3] - own[2] - own[1] + own[0])) * share[1];
        let back = (own[4] - own[0]) + share[0] * (own[5] - own[4] - own[1] + own[0]);
        let between = (own[6] - own[4] - own[2] + own[0])
            + share[0] * (own[7] - own[6] - own[5] + own[4] - own[3] + own[2] + own[1] - own[0]);
        let blended = (back + between * share[1]) * share[2] + front;
        let other = share[1 - axis];
        let (step, step_back) = if axis == 0 { (right_low, right_back) } else { (left_high, high_back) };
        let rise = (whole * other + (step_back - left_back - step + left_low)) * share[2]
            + (across * other + (step - left_low));
        frequency * (rise * slope_of_smooth(near[axis]) + blended)
    })
}

fn octaves(noise: &Noise, at: Vec3) -> [f32; 2] {
    let mut found = slopes(at, noise.frequency);
    let (mut frequency, mut strength, mut whole) = (noise.frequency, 1.0, 1.0);
    for _ in 1..noise.octaves {
        frequency *= noise.octave_scale;
        strength *= noise.octave_multiplier;
        whole += strength;
        let finer = slopes(at, frequency);
        found = std::array::from_fn(|axis| found[axis] + finer[axis] * strength);
    }
    found.map(|slope| slope / whole)
}

/// All particles of a system flow through one field, so those that are near each other go the same way.
pub fn field_of(seed: u32) -> Vec3 {
    let mut random = UnityRandom::new(seed as i32);
    Vec3::from_array([0; 3].map(|_| random.value() * 100.0))
}

pub fn flow(noise: &Noise, field: Vec3, at: Vec3, scrolled: f32) -> Vec3 {
    const APART: f32 = 100.0;
    let Vec3 { x, y, z } = at + field;
    let far = x + APART;
    let [first, second, third] = [
        octaves(noise, Vec3::new(z, y, scrolled + x)),
        octaves(noise, Vec3::new(far, z, scrolled + y)),
        octaves(noise, Vec3::new(y, far, scrolled + z)),
    ];
    Vec3::new(third[0] - second[1], first[0] - third[1], second[0] - first[1])
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::slopes;

    const ANSWERS: [[u32; 6]; 6] = [
        [0xc1b1_908f, 0xc394_11ca, 0x4202_3fc7, 0x3eb3_3333, 0x3dd9_bc0c, 0x3e30_6692],
        [0xc298_0693, 0x3fd5_a9eb, 0x428b_fae5, 0x3eb3_3333, 0xbde9_6a79, 0xbf1e_7ee2],
        [0xc358_e059, 0x436e_fa91, 0xc389_bb35, 0x3f00_0000, 0x3f63_d956, 0xbdc8_54eb],
        [0x435b_efe6, 0xc37b_82df, 0xc291_2d2d, 0x3f00_0000, 0xbea5_192a, 0x3def_5edb],
        [0xc31d_3153, 0x4259_073e, 0xc36e_ff93, 0x3eb3_3333, 0xbda8_35cb, 0x3e88_6f0c],
        [0xc369_6e76, 0x4324_8693, 0xc2fa_9618, 0x3e4c_cccd, 0x3e88_1e67, 0x3d3b_e84c],
    ];

    #[test]
    fn slopes_are_those_of_the_engine() {
        for [x, y, z, frequency, first, second] in ANSWERS {
            let at = Vec3::from_array([x, y, z].map(f32::from_bits));
            assert_eq!(slopes(at, f32::from_bits(frequency)).map(f32::to_bits), [first, second], "at {at}");
        }
    }
}

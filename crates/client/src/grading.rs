use glam::{Mat3, Vec3, Vec4};

pub const SLICES: usize = 32;
const MIDDLE_GRAY: f32 = 0.413_588_4;
const HALF_MAX: f32 = 65504.0;
const LUMINANCE: Vec3 = Vec3::new(0.2126, 0.7152, 0.0722);
const CURVE_STEPS: f32 = 128.0;

pub struct Neutral {
    pub black_in: f32,
    pub white_in: f32,
    pub black_out: f32,
    pub white_out: f32,
    pub white_level: f32,
    pub white_clip: f32,
}

pub struct Grading {
    pub tonemapping: Neutral,
    pub saturation: f32,
    pub contrast: f32,
}

const fn rows(rows: [[f32; 3]; 3]) -> Mat3 {
    let [a, b, c] = rows;
    Mat3::from_cols_array(&[a[0], b[0], c[0], a[1], b[1], c[1], a[2], b[2], c[2]])
}

const ACES_FROM_SRGB: Mat3 = rows([
    [0.439_701, 0.382_978, 0.177_335],
    [0.089_792_3, 0.813_423, 0.096_761_6],
    [0.017_544_0, 0.111_544, 0.870_704],
]);
const WIDE_FROM_ACES: Mat3 = rows([
    [1.451_439_3, -0.236_510_75, -0.214_928_57],
    [-0.076_553_77, 1.176_229_7, -0.099_675_93],
    [0.008_316_148, -0.006_032_45, 0.997_716_3],
]);
const SRGB_FROM_WIDE: Mat3 =
    rows([[1.70505, -0.62179, -0.08326], [-0.13026, 1.14080, -0.01055], [-0.02400, -0.12897, 1.15297]]);

fn each(value: Vec3, change: impl Fn(f32) -> f32) -> Vec3 {
    Vec3::from_array(value.to_array().map(change))
}

fn linear_from_log(value: f32) -> f32 {
    (10_f32.powf((value - 0.386_036) / 0.244_161) - 0.047_996) / 5.555_556
}

fn aces_log(value: f32) -> f32 {
    let value = value.clamp(0.0, HALF_MAX);
    let kept = if value < 0.000_030_517_57 { 0.000_015_258_78 + value * 0.5 } else { value };
    (kept.log2() + 9.72) / 17.52
}

fn aces_from_log(value: f32) -> f32 {
    let power = 2_f32.powf(value * 17.52 - 9.72);
    if value < -0.301_369_86 { (power - 2_f32.powi(-16)) * 2.0 } else { power.min(HALF_MAX) }
}

fn mix(from: f32, to: f32, share: f32) -> f32 {
    from + (to - from) * share
}

impl Neutral {
    fn curve(&self) -> impl Fn(f32) -> f32 {
        let black = (self.black_in * 20.0 + 1.0) / (self.black_out * 10.0 + 1.0);
        let white = (self.white_in / 20.0) / (1.0 - self.white_out / 20.0);
        let shoulder = 0.2;
        let linear = mix(0.57, 0.37, black).max(0.0);
        let angle = mix(0.01, 0.24, white);
        let toe = mix(0.02, 0.2, black).max(0.0);
        let (toe_rise, toe_run) = (0.02, 0.3);
        move |x| {
            let above = x * (shoulder * x + angle * linear) + toe * toe_rise;
            above / (x * (shoulder * x + linear) + toe * toe_run) - toe_rise / toe_run
        }
    }

    fn map(&self, color: Vec3) -> Vec3 {
        let curve = self.curve();
        let scale = 1.0 / curve(self.white_level);
        each(color, |value| curve(value.max(0.0) * scale) * scale / (self.white_clip / 10.0))
    }
}

/// The game stores its identity curves in a texture of 128 steps, so nothing gets past the last step.
fn through_identity_curve(value: f32) -> f32 {
    value.clamp(0.0, (CURVE_STEPS - 1.0) / CURVE_STEPS)
}

impl Grading {
    fn grade(&self, color: Vec3) -> Vec3 {
        let log = each(ACES_FROM_SRGB * color, aces_log);
        let gray = Vec3::splat(log.dot(LUMINANCE));
        let saturated = gray + self.saturation * (log - gray);
        let contrasted = (saturated - MIDDLE_GRAY) * self.contrast + MIDDLE_GRAY;
        let color = SRGB_FROM_WIDE * (WIDE_FROM_ACES * each(contrasted, aces_from_log));
        each(self.tonemapping.map(color), through_identity_curve)
    }

    pub fn table(&self) -> Vec<Vec4> {
        let last = (SLICES - 1) as f32;
        let place = |index: usize| linear_from_log(index as f32 / last);
        let mut table = Vec::with_capacity(SLICES * SLICES * SLICES);
        for green in 0..SLICES {
            for blue in 0..SLICES {
                for red in 0..SLICES {
                    table.push(self.grade(Vec3::new(place(red), place(green), place(blue))).extend(1.0));
                }
            }
        }
        table
    }
}

#[cfg(test)]
mod tests {
    use super::SLICES;
    use crate::painter::GAME_LOOK;

    #[test]
    fn the_table_is_the_one_the_game_computes() {
        let table = GAME_LOOK.grading.table();
        let recorded = [
            ([8, 8, 9], [0.039_367_68, 0.039_672_85, 0.063_293_46]),
            ([12, 20, 4], [0.0, 0.992_187_5, 0.0]),
            ([16, 16, 10], [0.626_953_1, 0.641_601_56, 0.030_761_72]),
            ([31, 31, 31], [0.992_187_5; 3]),
        ];
        for ([red, green, blue], expected) in recorded {
            let found = table[green * SLICES * SLICES + blue * SLICES + red].truncate();
            assert!((found - glam::Vec3::from(expected)).abs().max_element() < 0.001, "{found} for {expected:?}");
        }
    }
}

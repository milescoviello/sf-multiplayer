use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use sf_maps::draw::{ColorGrading, ColorGradingCurve, Curves, Tonemapping};

use super::graphics_utils::GraphicsUtils;
use super::post_processing_behaviour::Uber;
use crate::render::{Gpu, SCENE_FORMAT, view_of};

const SHADER: &str = include_str!("../shaders/post_processing/lut_generator.wgsl");
const LOG_LUT_SIZE: u32 = 32;
const CURVE_PRECISION: u32 = 128;

pub struct ColorGradingComponent {
    settings: ColorGrading,
    pub baked_lut: wgpu::Texture,
}

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniforms {
    balance: [f32; 4],
    lift: [f32; 4],
    inverse_gamma: [f32; 4],
    gain: [f32; 4],
    offset: [f32; 4],
    power: [f32; 4],
    slope_and_hue_shift: [f32; 4],
    channel_mixer: [[f32; 4]; 3],
    neutral_1: [f32; 4],
    neutral_2: [f32; 4],
    lut: [f32; 4],
    saturation: f32,
    contrast: f32,
    zero: u32,
    padding: u32,
}

fn half(value: f32) -> u16 {
    let bits = value.clamp(0.0, 65504.0).to_bits();
    let exponent = ((bits >> 23) & 0xff) as i32 - 112;
    let fraction = (bits & 0x007f_ffff) | 0x0080_0000;
    let shift = if exponent > 0 { 13 } else { 14 - exponent };
    if shift > 24 {
        return 0;
    }
    let base = if exponent > 0 { ((exponent as u32) << 10) - 0x400 } else { 0 };
    (base + ((fraction + (1 << (shift - 1))) >> shift)) as u16
}

fn standard_illuminant_y(x: f32) -> f32 {
    let x = f64::from(x);
    (f64::from(2.87_f32) * x - 3.0 * x * x - f64::from(0.275_095_08_f32)) as f32
}

fn cie_xy_to_lms(x: f32, y: f32) -> Vec3 {
    let cie_x = (f64::from(x) / f64::from(y)) as f32;
    let cie_z = ((1.0 - f64::from(x) - f64::from(y)) / f64::from(y)) as f32;
    let row =
        |[x, y, z]: [f32; 3]| (f64::from(x) * f64::from(cie_x) + f64::from(y) + f64::from(z) * f64::from(cie_z)) as f32;
    Vec3::new(row([0.7328, 0.4296, -0.1624]), row([-0.7036, 1.6975, 0.0061]), row([0.003, 0.0136, 0.9834]))
}

fn calculate_color_balance(temperature: f32, tint: f32) -> Vec3 {
    let (temperature, tint) = (temperature / 55.0, tint / 55.0);
    let x = 0.312_71 - temperature * if temperature < 0.0 { 0.1 } else { 0.05 };
    let y = standard_illuminant_y(x) + tint * 0.05;
    Vec3::new(0.949_237, 1.035_42, 1.087_28) / cie_xy_to_lms(x, y)
}

fn normalize_color([red, green, blue, alpha]: [f32; 4]) -> [f32; 4] {
    let mean = ((f64::from(red) + f64::from(green) + f64::from(blue)) / 3.0) as f32;
    if mean.abs() < f32::EPSILON * 8.0 {
        return [1.0, 1.0, 1.0, alpha];
    }
    [red / mean, green / mean, blue / mean, alpha]
}

fn from_the_mean(color: [f32; 4], change: impl Fn(f64) -> f64) -> Vec3 {
    let [red, green, blue, _] = normalize_color(color);
    let mean = ((f64::from(red) + f64::from(green) + f64::from(blue)) / 3.0) as f32;
    Vec3::from_array([red, green, blue].map(|part| change(f64::from(part) - f64::from(mean)) as f32))
}

fn clamp_vector(vector: Vec3, low: f32, high: f32) -> Vec3 {
    vector.clamp(Vec3::splat(low), Vec3::splat(high))
}

fn get_lift_value(lift: [f32; 4]) -> Vec3 {
    let added = f64::from(lift[3]);
    clamp_vector(from_the_mean(lift, |part| part * f64::from(0.1_f32) + added), -1.0, 1.0)
}

fn get_gamma_value(gamma: [f32; 4]) -> Vec3 {
    let added = f64::from(gamma[3] * if gamma[3] < 0.0 { 0.8 } else { 5.0 });
    let value = from_the_mean(gamma, |part| f64::from(2_f64.powf(part * 0.5) as f32) + added);
    clamp_vector(value.max(Vec3::splat(0.01)).recip(), 0.0, 5.0)
}

fn get_gain_value(gain: [f32; 4]) -> Vec3 {
    let added = f64::from(gain[3] * if gain[3] > 0.0 { 3.0 } else { 1.0 });
    clamp_vector(from_the_mean(gain, |part| f64::from(2_f64.powf(part * 0.5) as f32) + added), 0.0, 4.0)
}

fn get_slope_value(slope: [f32; 4]) -> Vec3 {
    let added = f64::from(slope[3] * 0.5);
    clamp_vector(from_the_mean(slope, |part| part * f64::from(0.1_f32) + added + 1.0), 0.0, 2.0)
}

fn get_power_value(power: [f32; 4]) -> Vec3 {
    let added = f64::from(power[3] * 0.5);
    let value = from_the_mean(power, |part| part * f64::from(0.1_f32) + added + 1.0);
    clamp_vector(value.max(Vec3::splat(0.01)).recip(), 0.5, 2.5)
}

fn get_offset_value(offset: [f32; 4]) -> Vec3 {
    let added = f64::from(offset[3] * 0.5);
    clamp_vector(from_the_mean(offset, |part| part * f64::from(0.05_f32) + added), -0.8, 0.8)
}

fn neutral_tonemapper(tones: &Tonemapping) -> [[f32; 4]; 2] {
    let black = (tones.black_in * 20.0 + 1.0) / (tones.black_out * 10.0 + 1.0);
    let white = (tones.white_in / 20.0) / (1.0 - tones.white_out / 20.0);
    let mix = |from: f32, to: f32, share: f32| {
        (f64::from(from) + (f64::from(to) - f64::from(from)) * f64::from(share)) as f32
    };
    [
        [0.2, mix(0.57, 0.37, black).max(0.0), mix(0.01, 0.24, white), mix(0.02, 0.2, black).max(0.0)],
        [0.02, 0.3, tones.white_level, tones.white_clip / 10.0],
    ]
}

fn evaluate(curve: &ColorGradingCurve, time: f32) -> f32 {
    if curve.curve.keys.is_empty() { curve.zero_value } else { sf_maps::evaluate(&curve.curve, time) }
}

fn curve_values(curves: &Curves) -> Vec<f32> {
    let rows = [
        [
            &curves.hue_by_hue,
            &curves.saturation_by_hue,
            &curves.saturation_by_saturation,
            &curves.saturation_by_luminance,
        ],
        [&curves.red, &curves.green, &curves.blue, &curves.master],
    ];
    let times = || (0..CURVE_PRECISION).map(|step| step as f32 / CURVE_PRECISION as f32);
    rows.iter().flat_map(|row| times().flat_map(move |time| row.map(|curve| evaluate(curve, time)))).collect()
}

fn get_curve_texture(gpu: &Gpu, curves: &Curves) -> wgpu::Texture {
    let texels: Vec<u16> = curve_values(curves).into_iter().map(half).collect();
    gpu.texture([CURVE_PRECISION, 2], SCENE_FORMAT, bytemuck::cast_slice(&texels))
}

fn generate_lut(gpu: &Gpu, utils: &mut GraphicsUtils, settings: &ColorGrading) -> wgpu::Texture {
    let baked_lut = gpu.target([LOG_LUT_SIZE * LOG_LUT_SIZE, LOG_LUT_SIZE], SCENE_FORMAT);
    let wide = |value: Vec3| value.extend(0.0).to_array();
    let [neutral_1, neutral_2] = neutral_tonemapper(&settings.tonemapping);
    let uniforms = Uniforms {
        balance: wide(calculate_color_balance(settings.temperature, settings.tint)),
        lift: wide(get_lift_value(settings.lift)),
        inverse_gamma: wide(get_gamma_value(settings.gamma)),
        gain: wide(get_gain_value(settings.gain)),
        offset: wide(get_offset_value(settings.offset)),
        power: wide(get_power_value(settings.power)),
        slope_and_hue_shift: get_slope_value(settings.slope).extend(settings.hue_shift / 360.0).to_array(),
        channel_mixer: settings.channel_mixer.map(|row| wide(row.into())),
        neutral_1,
        neutral_2,
        lut: [32.0, 2.0 / 4096.0, 1.0 / 64.0, 1.032_258],
        saturation: settings.saturation,
        contrast: settings.contrast,
        zero: 0,
        padding: 0,
    };
    let generate = utils.material(gpu, SHADER, &[("generate", SCENE_FORMAT)])[0];
    let curves = get_curve_texture(gpu, &settings.curves);
    let mut encoder = gpu.device.create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
    utils.blit(gpu, &mut encoder, generate, &uniforms, &[&curves], &view_of(&baked_lut));
    gpu.queue.submit([encoder.finish()]);
    baked_lut
}

impl ColorGradingComponent {
    pub fn new(gpu: &Gpu, utils: &mut GraphicsUtils, settings: ColorGrading) -> Self {
        Self { baked_lut: generate_lut(gpu, utils, &settings), settings }
    }

    pub fn prepare(&self, uber: &mut Uber) {
        let [width, height] = [self.baked_lut.width() as f32, self.baked_lut.height() as f32];
        let exposure = f64::from(self.settings.post_exposure * std::f32::consts::LN_2).exp() as f32;
        uber.log_lut = [1.0 / width, 1.0 / height, height - 1.0, exposure];
    }
}

#[cfg(test)]
mod tests {
    use super::{
        calculate_color_balance, get_gain_value, get_gamma_value, get_lift_value, get_offset_value, get_power_value,
        get_slope_value,
    };

    const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 0.0];

    #[test]
    fn the_inputs_of_the_color_table_are_the_ones_the_game_calculates() {
        assert_eq!(calculate_color_balance(0.0, 0.0).to_array(), [1.000_000_4, 0.999_999_3, 1.000_003_5]);
        let lift = get_lift_value([0.867_780_15, 0.906_321_9, 1.0, 0.0]);
        assert_eq!(lift.to_array(), [-0.006_155_562_6, -0.001_987_540_9, 0.008_143_104]);
        let gain = get_gain_value([1.0, 0.716_351_87, 0.328_607_38, 0.0]);
        assert_eq!(gain.to_array(), [1.175_692_7, 1.017_798_5, 0.835_688_5]);
        assert_eq!([get_lift_value(WHITE), get_offset_value(WHITE)].map(|value| value.to_array()), [[0.0; 3]; 2]);
        let ones = [get_gamma_value(WHITE), get_gain_value(WHITE), get_slope_value(WHITE), get_power_value(WHITE)];
        assert_eq!(ones.map(|value| value.to_array()), [[1.0; 3]; 4]);
    }
}

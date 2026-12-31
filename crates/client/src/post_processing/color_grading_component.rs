use super::approximately;
use super::builtin_debug_views_model::Mode;
use super::color_grading_model::{ColorGrading, ColorWheels, Curves, Tonemapper, Tonemapping};
use super::drawing::{Call, Drawing, Filter, Format, Natives, PictureFormat, Texture, Value, Wrap};
use super::post_processing_context::PostProcessingContext;

pub const SHADER: &str = "Lut_Generator";
const LOG_LUT_SIZE: i32 = 32;
const CURVE_PRECISION: i32 = 128;

#[derive(Clone, Copy, Debug, Default)]
pub struct ColorGradingComponent {
    grading_curves: Option<Texture>,
}

fn standard_illuminant_y(x: f32) -> f32 {
    let x = f64::from(x);
    (f64::from(2.87_f32) * x - 3.0 * x * x - f64::from(0.275_095_08_f32)) as f32
}

fn cie_xy_to_lms(x: f32, y: f32) -> [f32; 3] {
    let cie_x = (f64::from(x) / f64::from(y)) as f32;
    let cie_z = ((1.0 - f64::from(x) - f64::from(y)) / f64::from(y)) as f32;
    let row =
        |[x, y, z]: [f32; 3]| (f64::from(x) * f64::from(cie_x) + f64::from(y) + f64::from(z) * f64::from(cie_z)) as f32;
    [row([0.7328, 0.4296, -0.1624]), row([-0.7036, 1.6975, 0.0061]), row([0.003, 0.0136, 0.9834])]
}

fn calculate_color_balance(temperature: f32, tint: f32) -> [f32; 3] {
    const DAYLIGHT: [f32; 3] = [0.949_237, 1.035_42, 1.087_28];
    let (temperature, tint) = (temperature / 55.0, tint / 55.0);
    let step: f32 = if temperature < 0.0 { 0.1 } else { 0.05 };
    let x = (f64::from(0.312_71_f32) - f64::from(temperature) * f64::from(step)) as f32;
    let y = (f64::from(standard_illuminant_y(x)) + f64::from(tint) * f64::from(0.05_f32)) as f32;
    let light = cie_xy_to_lms(x, y);
    std::array::from_fn(|part| DAYLIGHT[part] / light[part])
}

fn normalize_color([red, green, blue, alpha]: [f32; 4]) -> [f32; 4] {
    let mean = mean_of([red, green, blue]);
    if approximately(mean, 0.0) {
        return [1.0, 1.0, 1.0, alpha];
    }
    [red / mean, green / mean, blue / mean, alpha]
}

fn mean_of([red, green, blue]: [f32; 3]) -> f32 {
    ((f64::from(red) + f64::from(green) + f64::from(blue)) / 3.0) as f32
}

fn from_the_mean(color: [f32; 4], change: impl Fn(f64) -> f64) -> [f32; 3] {
    let [red, green, blue, _] = normalize_color(color);
    let mean = f64::from(mean_of([red, green, blue]));
    [red, green, blue].map(|part| change(f64::from(part) - mean) as f32)
}

fn clamp_vector(vector: [f32; 3], low: f32, high: f32) -> [f32; 3] {
    vector.map(|part| part.clamp(low, high))
}

fn power_of_two(difference: f64) -> f64 {
    f64::from(2_f64.powf(f64::from((difference * 0.5) as f32)) as f32)
}

fn get_lift_value(lift: [f32; 4]) -> [f32; 3] {
    let added = f64::from(lift[3]);
    clamp_vector(from_the_mean(lift, |part| part * f64::from(0.1_f32) + added), -1.0, 1.0)
}

fn get_gamma_value(gamma: [f32; 4]) -> [f32; 3] {
    let added = f64::from(gamma[3] * if gamma[3] < 0.0 { 0.8 } else { 5.0 });
    let value = from_the_mean(gamma, |part| power_of_two(part) + added);
    clamp_vector(value.map(|part| 1.0 / part.max(0.01)), 0.0, 5.0)
}

fn get_gain_value(gain: [f32; 4]) -> [f32; 3] {
    let added = f64::from(gain[3] * if gain[3] > 0.0 { 3.0 } else { 1.0 });
    clamp_vector(from_the_mean(gain, |part| power_of_two(part) + added), 0.0, 4.0)
}

fn get_slope_value(slope: [f32; 4]) -> [f32; 3] {
    let added = f64::from(slope[3] * 0.5);
    clamp_vector(from_the_mean(slope, |part| part * f64::from(0.1_f32) + added + 1.0), 0.0, 2.0)
}

fn get_power_value(power: [f32; 4]) -> [f32; 3] {
    let added = f64::from(power[3] * 0.5);
    let value = from_the_mean(power, |part| part * f64::from(0.1_f32) + added + 1.0);
    clamp_vector(value.map(|part| 1.0 / part.max(0.01)), 0.5, 2.5)
}

fn get_offset_value(offset: [f32; 4]) -> [f32; 3] {
    let added = f64::from(offset[3] * 0.5);
    clamp_vector(from_the_mean(offset, |part| part * f64::from(0.05_f32) + added), -0.8, 0.8)
}

fn calculate_lift_gamma_gain(wheels: &ColorWheels) -> [[f32; 3]; 3] {
    [get_lift_value(wheels.lift), get_gamma_value(wheels.gamma), get_gain_value(wheels.gain)]
}

fn calculate_slope_power_offset(wheels: &ColorWheels) -> [[f32; 3]; 3] {
    [get_slope_value(wheels.slope), get_power_value(wheels.power), get_offset_value(wheels.offset)]
}

fn neutral_tonemapper(tones: &Tonemapping) -> [[f32; 4]; 2] {
    let one_more = |value: f32, scale: f64| (f64::from(value) * scale + 1.0) as f32;
    let black = one_more(tones.neutral_black_in, 20.0) / one_more(tones.neutral_black_out, 10.0);
    let white_out = (1.0 - f64::from(tones.neutral_white_out) / 20.0) as f32;
    let white = (tones.neutral_white_in / 20.0) / white_out;
    let mix = |from: f32, to: f32, share: f32| {
        (f64::from(from) + (f64::from(to) - f64::from(from)) * f64::from(share)) as f32
    };
    [
        [0.2, mix(0.57, 0.37, black).max(0.0), mix(0.01, 0.24, white), mix(0.02, 0.2, black).max(0.0)],
        [0.02, 0.3, tones.neutral_white_level, tones.neutral_white_clip / 10.0],
    ]
}

fn curve_values(curves: &mut Curves, natives: Natives) -> Vec<[f32; 4]> {
    curves.hue_by_hue.cache();
    curves.saturation_by_hue.cache();
    let above = [
        &curves.hue_by_hue,
        &curves.saturation_by_hue,
        &curves.saturation_by_saturation,
        &curves.saturation_by_luminance,
    ];
    let below = [&curves.red, &curves.green, &curves.blue, &curves.master];
    let times = || (0..CURVE_PRECISION).map(|step| step as f32 / CURVE_PRECISION as f32);
    let row = |curves: [&super::color_grading_curve::ColorGradingCurve; 4]| {
        times().map(|time| curves.map(|curve| curve.evaluate(time, natives.evaluate_curve))).collect::<Vec<_>>()
    };
    [row(above), row(below)].concat()
}

pub fn is_active(context: &PostProcessingContext) -> bool {
    context.profile.color_grading.is_enabled() && !*context.interrupted
}

fn is_log_lut_valid(drawing: &Drawing, lut: Option<Texture>) -> bool {
    drawing.is_created(lut) && lut.is_some_and(|lut| drawing.size(lut)[1] == LOG_LUT_SIZE)
}

fn new_log_lut(drawing: &mut Drawing) -> Texture {
    let lut = drawing.new_target([LOG_LUT_SIZE * LOG_LUT_SIZE, LOG_LUT_SIZE], 0, Format::ArgbHalf);
    drawing.set_filter(lut, Filter::Bilinear);
    drawing.set_wrap(lut, Wrap::Clamp);
    drawing.say(Call::SetsAnisotropy(lut, 0));
    lut
}

fn set_the_tones(drawing: &mut Drawing, material: &'static str, tones: &Tonemapping) {
    match tones.tonemapper {
        Tonemapper::Neutral => {
            drawing.say(Call::Enables(material, "TONEMAPPING_NEUTRAL"));
            let [first, second] = neutral_tonemapper(tones);
            drawing.set_vector(material, "_NeutralTonemapperParams1", first);
            drawing.set_vector(material, "_NeutralTonemapperParams2", second);
        }
        Tonemapper::Aces => drawing.say(Call::Enables(material, "TONEMAPPING_FILMIC")),
        Tonemapper::None => {}
    }
}

fn set_the_colors(drawing: &mut Drawing, material: &'static str, settings: &ColorGrading) {
    let basic = &settings.basic;
    drawing.set(material, "_HueShift", Value::Float(basic.hue_shift / 360.0));
    drawing.set(material, "_Saturation", Value::Float(basic.saturation));
    drawing.set(material, "_Contrast", Value::Float(basic.contrast));
    drawing.set_vector(material, "_Balance", calculate_color_balance(basic.temperature, basic.tint));
    let names = ["_Lift", "_InvGamma", "_Gain"].into_iter().zip(calculate_lift_gamma_gain(&settings.color_wheels));
    names.for_each(|(name, value)| drawing.set_vector(material, name, value));
    let names = ["_Slope", "_Power", "_Offset"].into_iter().zip(calculate_slope_power_offset(&settings.color_wheels));
    names.for_each(|(name, value)| drawing.set_vector(material, name, value));
    let names = ["_ChannelMixerRed", "_ChannelMixerGreen", "_ChannelMixerBlue"].into_iter().zip(settings.channel_mixer);
    names.for_each(|(name, value)| drawing.set_vector(material, name, value));
}

impl ColorGradingComponent {
    fn get_curve_texture(&mut self, context: &mut PostProcessingContext) -> Texture {
        const SIZE: [i32; 2] = [CURVE_PRECISION, 2];
        let drawing = &mut *context.drawing;
        let texture = *self.grading_curves.get_or_insert_with(|| {
            let texture = drawing.new_picture(SIZE, PictureFormat::RgbaHalf);
            drawing.say(Call::SetsAnisotropy(texture, 0));
            drawing.set_wrap(texture, Wrap::Clamp);
            drawing.set_filter(texture, Filter::Bilinear);
            texture
        });
        let values = curve_values(&mut context.profile.color_grading.settings.curves, drawing.natives);
        drawing.say(Call::Paints(texture, SIZE, values));
        drawing.say(Call::Applies(texture, false));
        texture
    }

    fn generate_lut(&mut self, context: &mut PostProcessingContext) {
        const LUT_PARAMETERS: [f32; 4] = [32.0, 2.0 / 4096.0, 1.0 / 64.0, 1.032_258];
        let before = context.profile.color_grading.baked_lut;
        if !is_log_lut_valid(context.drawing, before) {
            context.drawing.destroy(before);
            context.profile.color_grading.baked_lut = Some(new_log_lut(context.drawing));
        }
        let material = context.material(SHADER);
        context.drawing.set_vector(material, "_LutParams", LUT_PARAMETERS);
        context.drawing.say(Call::ForgetsKeywords(material));
        let settings = &context.profile.color_grading.settings;
        set_the_tones(context.drawing, material, &settings.tonemapping);
        set_the_colors(context.drawing, material, settings);
        let curves = self.get_curve_texture(context);
        context.drawing.set(material, "_Curves", Value::Texture(Some(curves)));
        context.drawing.blit(None, context.profile.color_grading.baked_lut, material, 0);
    }

    pub fn prepare(&mut self, context: &mut PostProcessingContext, uber: &'static str) {
        let model = &context.profile.color_grading;
        if model.is_dirty || !is_log_lut_valid(context.drawing, model.baked_lut) {
            self.generate_lut(context);
            context.profile.color_grading.is_dirty = false;
        }
        let shows_the_log = context.profile.debug_views.is_mode_active(Mode::PreGradingLog);
        let keyword = if shows_the_log { "COLOR_GRADING_LOG_VIEW" } else { "COLOR_GRADING" };
        let model = &context.profile.color_grading;
        let exposure = model.settings.basic.post_exposure * std::f32::consts::LN_2;
        let Some(lut) = model.baked_lut else { return };
        let [width, height] = context.drawing.size(lut).map(|side| side as f32);
        context.drawing.say(Call::Enables(uber, keyword));
        context.drawing.set(uber, "_LogLut", Value::Texture(Some(lut)));
        context.drawing.set_vector(uber, "_LogLut_Params", [1.0 / width, 1.0 / height, height - 1.0]);
        context.drawing.set(uber, "_ExposureEV", Value::Float(f64::from(exposure).exp() as f32));
    }

    pub fn on_disable(&mut self, context: &mut PostProcessingContext) {
        context.drawing.destroy(self.grading_curves.take());
        context.drawing.destroy(context.profile.color_grading.baked_lut.take());
    }
}

pub fn on_gui(context: &mut PostProcessingContext) {
    context.show(context.profile.color_grading.baked_lut);
}

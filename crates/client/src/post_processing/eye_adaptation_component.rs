use super::builtin_debug_views_model::Mode;
use super::drawing::{Call, Drawing, Filter, Format, Program, Texture, Value, Wrap};
use super::eye_adaptation_model::{EyeAdaptation, EyeAdaptationType};
use super::post_processing_context::PostProcessingContext;

const SHADER: &str = "Eye_Adaptation";
const HISTOGRAM_BINS: usize = 64;
const HISTOGRAM_THREADS: f32 = 16.0;

#[derive(Clone, Debug)]
pub struct EyeAdaptationComponent {
    has_the_program: bool,
    has_the_buffer: bool,
    auto_exposure_pool: [Option<Texture>; 2],
    auto_exposure_ping_pong: usize,
    debug_histogram: Option<Texture>,
    is_first_frame: bool,
}

impl Default for EyeAdaptationComponent {
    fn default() -> Self {
        Self {
            has_the_program: false,
            has_the_buffer: false,
            auto_exposure_pool: [None; 2],
            auto_exposure_ping_pong: 0,
            debug_histogram: None,
            is_first_frame: true,
        }
    }
}

pub fn is_active(context: &PostProcessingContext) -> bool {
    context.profile.eye_adaptation.enabled && context.drawing.card.supports_compute_shaders && !*context.interrupted
}

fn histogram_scale_offset_res(context: &PostProcessingContext) -> [f32; 4] {
    let settings = &context.profile.eye_adaptation.settings;
    let scale = 1.0 / (settings.log_max - settings.log_min) as f32;
    let [width, height] = context.size().map(|side| (side as f32 / 2.0).floor());
    [scale, -settings.log_min as f32 * scale, width, height]
}

fn luminance(stops: f32) -> f32 {
    f64::from(stops * std::f32::consts::LN_2).exp() as f32
}

impl EyeAdaptationComponent {
    pub fn reset_history(&mut self) {
        self.is_first_frame = true;
    }

    pub fn on_enable(&mut self) {
        self.is_first_frame = true;
    }

    pub fn on_disable(&mut self, drawing: &mut Drawing) {
        self.auto_exposure_pool.into_iter().for_each(|texture| drawing.destroy(texture));
        if std::mem::take(&mut self.has_the_buffer) {
            drawing.say(Call::DropsBuffer);
        }
        if let Some(histogram) = drawing.exists(self.debug_histogram.take()) {
            drawing.say(Call::Empties(histogram));
        }
    }

    pub fn prepare(&mut self, context: &mut PostProcessingContext, source: Texture) -> Texture {
        if !std::mem::replace(&mut self.has_the_program, true) {
            context.drawing.say(Call::LoadsProgram("Shaders/EyeHistogram"));
        }
        let material = context.material(SHADER);
        context.drawing.say(Call::ForgetsKeywords(material));
        if !std::mem::replace(&mut self.has_the_buffer, true) {
            context.drawing.say(Call::MakesBuffer(HISTOGRAM_BINS));
        }
        let scale = histogram_scale_offset_res(context);
        let format = context.drawing.surface(source).format;
        let half = context.get([scale[2] as i32, scale[3] as i32], format);
        context.drawing.copy(Some(source), Some(half));
        for texture in &mut self.auto_exposure_pool {
            if !context.drawing.is_created(*texture) {
                *texture = Some(context.drawing.new_target([1, 1], 0, Format::RFloat));
            }
        }
        count_the_light(context.drawing, half, scale);
        context.release(half);
        set_the_settings(context.drawing, material, context.profile.eye_adaptation.settings, scale);
        let exposure = self.adapt(context, material);
        if context.profile.debug_views.is_mode_active(Mode::EyeAdaptation) {
            self.draw_the_histogram(context.drawing, material);
        }
        self.is_first_frame = false;
        exposure
    }

    fn adapt(&mut self, context: &mut PostProcessingContext, material: &'static str) -> Texture {
        let kind = context.profile.eye_adaptation.settings.adaptation_type;
        let [first, second] = self.auto_exposure_pool;
        if self.is_first_frame {
            context.drawing.blit(None, first, material, 1);
            context.drawing.copy(first, second);
            return first.expect("it was just made");
        }
        let next = self.auto_exposure_ping_pong;
        let (from, to) = (self.auto_exposure_pool[(next + 1) % 2], self.auto_exposure_pool[(next + 2) % 2]);
        context.drawing.blit(from, to, material, i32::from(kind == EyeAdaptationType::Fixed));
        self.auto_exposure_ping_pong = (next + 3) % 2;
        to.expect("it was just made")
    }

    fn draw_the_histogram(&mut self, drawing: &mut Drawing, material: &'static str) {
        const SIZE: [i32; 2] = [256, 128];
        if !drawing.is_created(self.debug_histogram) {
            let histogram = drawing.new_target(SIZE, 0, Format::Argb32);
            drawing.set_filter(histogram, Filter::Point);
            drawing.set_wrap(histogram, Wrap::Clamp);
            self.debug_histogram = Some(histogram);
        }
        drawing.set(material, "_DebugWidth", Value::Float(SIZE[0] as f32));
        drawing.blit(None, self.debug_histogram, material, 2);
    }

    pub fn on_gui(&self, context: &mut PostProcessingContext) {
        if context.drawing.is_created(self.debug_histogram) {
            context.show(self.debug_histogram);
        }
    }
}

fn count_the_light(drawing: &mut Drawing, picture: Texture, scale: [f32; 4]) {
    const KERNEL: i32 = 3;
    let groups = drawing.size(picture).map(|side| (side as f32 / HISTOGRAM_THREADS).ceil() as i32);
    let steps = [
        Program::Finds("KEyeHistogram"),
        Program::SetsBuffer(KERNEL, "_Histogram"),
        Program::SetsTexture(KERNEL, "_Source", picture),
        Program::SetsVector("_ScaleOffsetRes", scale),
        Program::Runs(KERNEL, [groups[0], groups[1], 1]),
    ];
    drawing.say(Call::FillsBuffer(HISTOGRAM_BINS));
    drawing.calls.extend(steps.map(Call::Program));
}

fn set_the_settings(drawing: &mut Drawing, material: &'static str, settings: EyeAdaptation, scale: [f32; 4]) {
    let high = settings.high_percent.clamp(1.01, 99.0);
    let low = clamped(settings.low_percent, 1.0, high - 0.01);
    let light = [low * 0.01, high * 0.01, luminance(settings.min_luminance), luminance(settings.max_luminance)];
    drawing.set(material, "_Histogram", Value::Buffer);
    drawing.set_vector(material, "_Params", light);
    drawing.set_vector(material, "_Speed", [settings.speed_down, settings.speed_up]);
    drawing.set_vector(material, "_ScaleOffsetRes", scale);
    drawing.set(material, "_ExposureCompensation", Value::Float(settings.key_value));
    if settings.dynamic_key_value {
        drawing.say(Call::Enables(material, "AUTO_KEY_VALUE"));
    }
}

fn clamped(value: f32, low: f32, high: f32) -> f32 {
    if value < low { low } else { value.min(high) }
}

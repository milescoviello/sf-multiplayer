use super::builtin_debug_views_model::Mode;
use super::drawing::{Call, Drawing, Format, ReadWrite, Texture, Value};
use super::post_processing_context::PostProcessingContext;

pub const SHADER: &str = "Depth_Of_Field";

#[derive(Clone, Copy, Debug, Default)]
pub struct DepthOfFieldComponent {
    coc_history: Option<Texture>,
}

#[derive(Clone, Copy, Debug)]
pub struct Smoothing {
    pub jitter: [f32; 2],
    pub blending: f32,
}

pub fn is_active(context: &PostProcessingContext) -> bool {
    let knows_the_format = context.drawing.card.formats.contains(&Format::ArgbHalf);
    context.profile.depth_of_field.enabled && knows_the_format && !*context.interrupted
}

fn calculate_focal_length(context: &PostProcessingContext) -> f32 {
    const HALF_THE_FILM_HEIGHT: f64 = 0.012_f32 as f64;
    let settings = &context.profile.depth_of_field.settings;
    if !settings.use_camera_fov {
        return settings.focal_length / 1000.0;
    }
    let angle = context.drawing.camera.field_of_view * (std::f32::consts::PI / 180.0);
    (HALF_THE_FILM_HEIGHT / f64::from(f64::from(0.5 * angle).tan() as f32)) as f32
}

fn calculate_max_coc_radius(context: &PostProcessingContext, screen_height: i32) -> f32 {
    const LARGEST: f32 = 0.05;
    let radius = context.profile.depth_of_field.settings.kernel_size as i32 as f32 * 4.0 + 6.0;
    (radius / screen_height as f32).min(LARGEST)
}

fn select_format(drawing: &Drawing, primary: Format, secondary: Format) -> Format {
    let known = [primary, secondary].into_iter().find(|format| drawing.card.formats.contains(format));
    known.unwrap_or(Format::Default)
}

impl DepthOfFieldComponent {
    fn check_history(&self, drawing: &Drawing, size: [i32; 2]) -> bool {
        self.coc_history.is_some_and(|history| drawing.is_created(Some(history)) && drawing.size(history) == size)
    }

    pub fn prepare(
        &mut self,
        context: &mut PostProcessingContext,
        source: Texture,
        uber: &'static str,
        smoothing: Option<Smoothing>,
    ) {
        const FILM_HEIGHT: f64 = 0.024_f32 as f64;
        let settings = context.profile.depth_of_field.settings;
        let coc_format = select_format(context.drawing, Format::R8, Format::RHalf);
        let focal_length = calculate_focal_length(context);
        let distance = settings.focus_distance.max(focal_length);
        let [width, height] = context.drawing.size(source);
        let aspect = width as f32 / height as f32;
        let wide = f64::from(focal_length);
        let behind_the_lens = f64::from(settings.aperture) * (f64::from(distance) - wide);
        let lens = (wide * wide / (behind_the_lens * FILM_HEIGHT * 2.0)) as f32;
        let max_coc = calculate_max_coc_radius(context, height);
        let material = context.material(SHADER);
        let numbers = [
            ("_Distance", distance),
            ("_LensCoeff", lens),
            ("_MaxCoC", max_coc),
            ("_RcpMaxCoC", 1.0 / max_coc),
            ("_RcpAspect", 1.0 / aspect),
        ];
        for (name, value) in numbers {
            context.drawing.set(material, name, Value::Float(value));
        }
        let size = context.size();
        let mut coc = context.get(size, coc_format);
        context.drawing.blit(None, Some(coc), material, 0);
        if let Some(smoothing) = smoothing {
            coc = self.smooth(context, material, coc, smoothing, coc_format);
        }
        let half = size.map(|side| side / 2);
        let blurred = context.get(half, Format::ArgbHalf);
        context.drawing.set(material, "_CoCTex", Value::Texture(Some(coc)));
        context.drawing.blit(Some(source), Some(blurred), material, 2);
        let between = context.get(half, Format::ArgbHalf);
        context.drawing.blit(Some(blurred), Some(between), material, 3 + settings.kernel_size as i32);
        context.drawing.blit(Some(between), Some(blurred), material, 7);
        context.drawing.set_vector(uber, "_DepthOfFieldParams", [distance, lens, max_coc]);
        if context.profile.debug_views.is_mode_active(Mode::FocusPlane) {
            context.drawing.say(Call::Enables(uber, "DEPTH_OF_FIELD_COC_VIEW"));
            context.interrupt();
        } else {
            context.drawing.set(uber, "_DepthOfFieldTex", Value::Texture(Some(blurred)));
            context.drawing.set(uber, "_DepthOfFieldCoCTex", Value::Texture(Some(coc)));
            context.drawing.say(Call::Enables(uber, "DEPTH_OF_FIELD"));
        }
        context.release(between);
    }

    fn smooth(
        &mut self,
        context: &mut PostProcessingContext,
        material: &'static str,
        coc: Texture,
        Smoothing { jitter, blending }: Smoothing,
        format: Format,
    ) -> Texture {
        let size = context.size();
        context.drawing.set(material, "_CoCTex", Value::Texture(Some(coc)));
        let blending = if self.check_history(context.drawing, size) { blending } else { 0.0 };
        context.drawing.set_vector(material, "_TaaParams", [jitter[0], jitter[1], blending]);
        let next = context.drawing.get_temporary(size, 0, format, ReadWrite::Default);
        context.drawing.blit(self.coc_history, Some(next), material, 1);
        context.release(coc);
        if let Some(history) = self.coc_history.replace(next) {
            context.drawing.release_temporary(history);
        }
        next
    }

    pub fn on_disable(&mut self, drawing: &mut Drawing) {
        if let Some(history) = self.coc_history.take() {
            drawing.release_temporary(history);
        }
    }
}

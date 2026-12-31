use super::antialiasing_model::{Method, Taa};
use super::drawing::{Call, Format, ReadWrite, Texture, Value};
use super::graphics_utils;
use super::post_processing_context::PostProcessingContext;

const SHADER: &str = "Temporal_Anti-aliasing";
const SAMPLE_COUNT: i32 = 8;

#[derive(Clone, Debug)]
pub struct TaaComponent {
    sample_index: i32,
    reset_history: bool,
    history_texture: Option<Texture>,
    pub jitter_vector: [f32; 2],
}

impl Default for TaaComponent {
    fn default() -> Self {
        Self { sample_index: 0, reset_history: true, history_texture: None, jitter_vector: [0.0; 2] }
    }
}

impl TaaComponent {
    pub fn is_active(context: &PostProcessingContext) -> bool {
        let (model, card) = (&context.profile.antialiasing, &context.drawing.card);
        model.enabled
            && model.settings.method == Method::Taa
            && card.supports_motion_vectors
            && card.render_targets >= 2
            && !*context.interrupted
    }

    pub fn reset_history(&mut self) {
        self.reset_history = true;
    }
}

impl TaaComponent {
    pub fn set_projection_matrix(
        &mut self,
        context: &mut PostProcessingContext,
        jittered: Option<fn([f32; 2]) -> [f32; 16]>,
    ) {
        let taa = context.profile.antialiasing.settings.taa;
        let offset = self.generate_random_offset().map(|own| own * taa.jitter_spread);
        let camera = context.drawing.camera;
        context.drawing.say(Call::WouldSeeThrough(camera.projection));
        let projection = if let Some(jittered) = jittered {
            jittered(offset)
        } else if camera.is_orthographic {
            orthographic_projection(context, offset)
        } else {
            perspective_projection(context, offset)
        };
        context.drawing.camera.projection = projection;
        context.drawing.say(Call::SeesThrough(projection));
        context.drawing.say(Call::StopsShakingWhatIsTransparent);
        let jitter = [offset[0] / context.width() as f32, offset[1] / context.height() as f32];
        let material = context.material(SHADER);
        context.drawing.set_vector(material, "_Jitter", jitter);
        self.jitter_vector = jitter;
    }

    pub fn render(&mut self, context: &mut PostProcessingContext, source: Texture, destination: Texture) {
        const REST_OF_THE_BLEND: f32 = 6000.0;
        let material = context.material(SHADER);
        let taa: Taa = context.profile.antialiasing.settings.taa;
        let is_orthographic = context.drawing.camera.is_orthographic;
        let drawing = &mut *context.drawing;
        drawing.say(Call::ForgetsKeywords(material));
        let (size, format) = (drawing.size(source), drawing.surface(source).format);
        let fits = self.history_texture.is_some_and(|history| drawing.size(history) == size);
        if self.reset_history || !fits {
            if let Some(history) = self.history_texture {
                drawing.release_temporary(history);
            }
            let history = history_texture(drawing, size, format);
            self.history_texture = Some(history);
            drawing.blit(Some(source), Some(history), material, 2);
        }
        let blend = [taa.stationary_blending, taa.motion_blending, REST_OF_THE_BLEND];
        drawing.set_vector(material, "_SharpenParameters", [taa.sharpen]);
        drawing.set_vector(material, "_FinalBlendParameters", blend);
        drawing.set(material, "_MainTex", Value::Texture(Some(source)));
        drawing.set(material, "_HistoryTex", Value::Texture(self.history_texture));
        let next = history_texture(drawing, size, format);
        drawing.say(Call::AimsAt([destination, next], source));
        graphics_utils::blit(drawing, material, i32::from(is_orthographic));
        if let Some(history) = self.history_texture.replace(next) {
            drawing.release_temporary(history);
        }
        self.reset_history = false;
    }

    fn generate_random_offset(&mut self) -> [f32; 2] {
        const REPEATS_AFTER: i32 = 0x400;
        let offset = [2, 3].map(|radix| halton_value(self.sample_index % REPEATS_AFTER, radix));
        self.sample_index += 1;
        if self.sample_index >= SAMPLE_COUNT {
            self.sample_index = 0;
        }
        offset
    }

    pub fn on_disable(&mut self, context: &mut PostProcessingContext) {
        if let Some(history) = self.history_texture.take() {
            context.drawing.release_temporary(history);
        }
        self.sample_index = 0;
        self.reset_history();
    }
}

fn history_texture(drawing: &mut super::drawing::Drawing, size: [i32; 2], format: Format) -> Texture {
    drawing.get_temporary(size, 0, format, ReadWrite::Default)
}

fn halton_value(mut index: i32, radix: i32) -> f32 {
    let (mut value, mut share) = (0.0_f32, 1.0 / radix as f32);
    while index > 0 {
        value = (f64::from(value) + f64::from(index % radix) * f64::from(share)) as f32;
        index /= radix;
        share /= radix as f32;
    }
    value
}

fn scaled(offset: f32, half: f32, pixels: i32) -> f32 {
    (f64::from(offset) * (f64::from(half) / (0.5 * f64::from(pixels as f32)))) as f32
}

fn perspective_projection(context: &PostProcessingContext, offset: [f32; 2]) -> [f32; 16] {
    const HALF_A_DEGREE: f32 = std::f32::consts::PI / 360.0;
    let camera = &context.drawing.camera;
    let half_height = f64::from(HALF_A_DEGREE * camera.field_of_view).tan() as f32;
    let half_width = half_height * camera.aspect;
    let x = f64::from(scaled(offset[0], half_width, camera.size[0]));
    let y = f64::from(scaled(offset[1], half_height, camera.size[1]));
    let (near, far) = (f64::from(camera.near), f64::from(camera.far));
    let at_the_near_plane = |value: f64| f64::from((value * near) as f32);
    let [half_width, half_height] = [half_width, half_height].map(f64::from);
    let (left, right) = (at_the_near_plane(x - half_width), at_the_near_plane(x + half_width));
    let (top, bottom) = (at_the_near_plane(y + half_height), at_the_near_plane(y - half_height));
    let mut matrix = [0.0; 16];
    matrix[0] = (2.0 * near / (right - left)) as f32;
    matrix[8] = ((right + left) / (right - left)) as f32;
    matrix[5] = (2.0 * near / (top - bottom)) as f32;
    matrix[9] = ((top + bottom) / (top - bottom)) as f32;
    matrix[10] = ((0.0 - (far + near)) / (far - near)) as f32;
    matrix[14] = ((0.0 - 2.0 * far * near) / (far - near)) as f32;
    matrix[11] = -1.0;
    matrix
}

fn orthographic_projection(context: &PostProcessingContext, offset: [f32; 2]) -> [f32; 16] {
    let camera = &context.drawing.camera;
    let half_height = camera.orthographic_size;
    let half_width = half_height * camera.aspect;
    let (x, y) = (scaled(offset[0], half_width, camera.size[0]), scaled(offset[1], half_height, camera.size[1]));
    let sides = [x - half_width, x + half_width, y - half_height, y + half_height, camera.near, camera.far];
    (context.drawing.natives.orthographic)(sides)
}

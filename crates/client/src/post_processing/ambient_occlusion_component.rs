use super::builtin_debug_views_model::Mode;
use super::drawing::{Call, CameraEvent, Filter, FogMode, Format, Later, Place, ReadWrite, Room, Value};
use super::graphics_utils::GraphicsUtils;
use super::post_processing_context::PostProcessingContext;
use super::{BLIT, DEPTH, DEPTH_NORMALS};

const SHADER: &str = "Ambient_Occlusion";
const COMPOSITION: i32 = 7;
const DEBUG_VIEW: i32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum OcclusionSource {
    DepthTexture,
    DepthNormalsTexture,
    GBuffer,
}

fn occlusion_source(context: &PostProcessingContext) -> OcclusionSource {
    let settings = &context.profile.ambient_occlusion.settings;
    if context.is_g_buffer_available() && !settings.force_forward_compatibility {
        return OcclusionSource::GBuffer;
    }
    if settings.high_precision { OcclusionSource::DepthTexture } else { OcclusionSource::DepthNormalsTexture }
}

fn is_ambient_only_supported(context: &PostProcessingContext) -> bool {
    let settings = &context.profile.ambient_occlusion.settings;
    context.is_hdr()
        && settings.ambient_only
        && context.is_g_buffer_available()
        && !settings.force_forward_compatibility
}

pub fn enable_fog_keyword(context: &mut PostProcessingContext, material: &'static str) {
    let keyword = match context.drawing.settings.fog_mode {
        FogMode::Linear => "FOG_LINEAR",
        FogMode::Exponential => "FOG_EXP",
        FogMode::ExponentialSquared => "FOG_EXP2",
    };
    context.drawing.say(Call::Enables(material, keyword));
}

fn prepare_the_material(context: &mut PostProcessingContext, material: &'static str) {
    let settings = context.profile.ambient_occlusion.settings;
    let has_fog = !context.is_g_buffer_available() && context.drawing.settings.fog;
    let drawing = &mut *context.drawing;
    drawing.say(Call::ForgetsKeywords(material));
    drawing.set(material, "_Intensity", Value::Float(settings.intensity));
    drawing.set(material, "_Radius", Value::Float(settings.radius));
    drawing.set(material, "_Downsample", Value::Float(if settings.downsampling { 0.5 } else { 1.0 }));
    drawing.set(material, "_SampleCount", Value::Int(settings.sample_count as i32));
    if !has_fog {
        return drawing.say(Call::Enables(material, "FOG_OFF"));
    }
    let fog = drawing.settings;
    drawing.set_vector(material, "_FogParams", [fog.fog_density, fog.fog_start, fog.fog_end]);
    enable_fog_keyword(context, material);
}

pub struct AmbientOcclusionComponent;

impl AmbientOcclusionComponent {
    pub fn is_active(context: &PostProcessingContext) -> bool {
        let model = &context.profile.ambient_occlusion;
        model.enabled && model.settings.intensity > 0.0 && !*context.interrupted
    }

    pub fn get_camera_flags(context: &PostProcessingContext) -> i32 {
        match occlusion_source(context) {
            OcclusionSource::DepthTexture => DEPTH | DEPTH_NORMALS,
            OcclusionSource::DepthNormalsTexture => DEPTH_NORMALS,
            OcclusionSource::GBuffer => 0,
        }
    }

    pub fn get_camera_event(context: &PostProcessingContext) -> CameraEvent {
        let is_shown = context.profile.debug_views.is_mode_active(Mode::AmbientOcclusion);
        if is_ambient_only_supported(context) && !is_shown {
            CameraEvent::BeforeReflections
        } else {
            CameraEvent::BeforeImageEffectsOpaque
        }
    }

    pub fn populate_command_buffer(context: &mut PostProcessingContext, utils: &mut GraphicsUtils) {
        let is_downsampling = context.profile.ambient_occlusion.settings.downsampling;
        let blit = context.material(BLIT);
        let material = context.material(SHADER);
        prepare_the_material(context, material);
        let size = context.size();
        let source = occlusion_source(context);
        let room = |name, size| Room {
            name,
            size,
            depth: 0,
            filter: Filter::Bilinear,
            format: Format::Argb32,
            kind: ReadWrite::Linear,
        };
        let draws = |from: Place, to: Place, pass| Later::Draws { from, to, material: Some(material), pass };
        let [raw, half_blurred, blurred] =
            ["_OcclusionTexture1", "_OcclusionTexture2", "_OcclusionTexture"].map(|name| (name, Place::Named(name)));
        let first_blur = if source == OcclusionSource::GBuffer { 4 } else { 3 };
        let steps = [
            Later::Takes(room(raw.0, size.map(|side| if is_downsampling { side / 2 } else { side }))),
            draws(Place::Nothing, raw.1, source as i32),
            Later::Takes(room(half_blurred.0, size)),
            Later::SetsTexture("_MainTex", raw.1),
            draws(raw.1, half_blurred.1, first_blur),
            Later::GivesBack(raw.0),
            Later::Takes(room(blurred.0, size)),
            Later::SetsTexture("_MainTex", half_blurred.1),
            draws(half_blurred.1, blurred.1, 5),
            Later::GivesBack(half_blurred.0),
        ];
        context.drawing.calls.extend(steps.map(Call::Later));
        if context.profile.debug_views.is_mode_active(Mode::AmbientOcclusion) {
            context.drawing.later(Later::SetsTexture("_MainTex", blurred.1));
            context.drawing.later(draws(blurred.1, Place::CameraTarget, DEBUG_VIEW));
            context.interrupt();
        } else if is_ambient_only_supported(context) {
            context.drawing.later(Later::AimsAt([Place::GBuffer0, Place::CameraTarget], Place::CameraTarget));
            utils.make_the_quad(context.drawing);
            context.drawing.later(Later::DrawsAShape { material, pass: COMPOSITION });
        } else {
            let format = context.default_format();
            let temporary = Place::Named("_TempRT");
            let steps = [
                Later::Takes(Room { format, kind: ReadWrite::Default, ..room("_TempRT", size) }),
                Later::Draws { from: Place::CameraTarget, to: temporary, material: Some(blit), pass: 0 },
                Later::SetsTexture("_MainTex", temporary),
                draws(temporary, Place::CameraTarget, 6),
                Later::GivesBack("_TempRT"),
            ];
            context.drawing.calls.extend(steps.map(Call::Later));
        }
        context.drawing.later(Later::GivesBack(blurred.0));
    }
}

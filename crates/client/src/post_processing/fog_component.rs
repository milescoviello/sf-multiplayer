use super::ambient_occlusion_component::enable_fog_keyword;
use super::drawing::{Call, Filter, Later, Place, ReadWrite, Room, Value};
use super::post_processing_context::PostProcessingContext;

const SHADER: &str = "Fog";

pub fn is_active(context: &PostProcessingContext) -> bool {
    let has_fog = context.is_g_buffer_available() && context.drawing.settings.fog;
    context.profile.fog.enabled && has_fog && !*context.interrupted
}

pub fn populate_command_buffer(context: &mut PostProcessingContext) {
    const DEPTH_BITS: i32 = 24;
    let excludes_the_sky = context.profile.fog.settings.exclude_skybox;
    let material = context.material(SHADER);
    let drawing = &mut *context.drawing;
    drawing.say(Call::ForgetsKeywords(material));
    let fog = drawing.settings;
    let [red, green, blue, alpha] = fog.fog_color;
    let linear = drawing.natives.gamma_to_linear;
    let color = if drawing.card.is_linear { [linear(red), linear(green), linear(blue), alpha] } else { fog.fog_color };
    drawing.set_vector(material, "_FogColor", color);
    drawing.set(material, "_Density", Value::Float(fog.fog_density));
    drawing.set(material, "_Start", Value::Float(fog.fog_start));
    drawing.set(material, "_End", Value::Float(fog.fog_end));
    enable_fog_keyword(context, material);
    let room = Room {
        name: "_TempRT",
        size: context.size(),
        depth: DEPTH_BITS,
        filter: Filter::Bilinear,
        format: context.default_format(),
        kind: ReadWrite::Default,
    };
    let (camera, temporary) = (Place::CameraTarget, Place::Named("_TempRT"));
    let steps = [
        Later::Takes(room),
        Later::Draws { from: camera, to: temporary, material: None, pass: -1 },
        Later::Draws { from: temporary, to: camera, material: Some(material), pass: i32::from(excludes_the_sky) },
        Later::GivesBack("_TempRT"),
    ];
    context.drawing.calls.extend(steps.map(Call::Later));
}

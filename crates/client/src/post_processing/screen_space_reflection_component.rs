use super::DEPTH;
use super::drawing::{Call, Camera, Filter, Format, Later, Place, ReadWrite, Room, Value};
use super::post_processing_context::PostProcessingContext;
use super::screen_space_reflection_model::{SSRReflectionBlendType, SSRResolution};

const SHADER: &str = "Screen_Space_Reflection";
const REFLECTION_TEXTURES: [&str; 5] =
    ["_ReflectionTexture0", "_ReflectionTexture1", "_ReflectionTexture2", "_ReflectionTexture3", "_ReflectionTexture4"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PassIndex {
    RayTraceStep,
    CompositeFinal,
    Blur,
    CompositeSsr,
    MinMipGeneration,
    HitPointToReflections,
    BilateralKeyPack,
    BlitDepthAsCsz,
    PoissonBlur,
}

pub const CAMERA_FLAGS: i32 = DEPTH;

fn set_the_settings(context: &mut PostProcessingContext, material: &'static str) {
    const IS_BILATERAL_UPSAMPLING: bool = true;
    const TREATS_BACKFACE_HIT_AS_MISS: bool = false;
    const TRACES_BEHIND_OBJECTS: bool = true;
    const SUPPRESSES_HIGHLIGHTS: bool = false;
    let settings = context.profile.screen_space_reflection.settings;
    let whole = [
        ("_RayStepSize", settings.reflection.step_size),
        ("_AdditiveReflection", i32::from(settings.reflection.blend_type == SSRReflectionBlendType::Additive)),
        ("_BilateralUpsampling", i32::from(IS_BILATERAL_UPSAMPLING)),
        ("_TreatBackfaceHitAsMiss", i32::from(TREATS_BACKFACE_HIT_AS_MISS)),
        ("_AllowBackwardsRays", i32::from(settings.reflection.reflect_backfaces)),
        ("_TraceBehindObjects", i32::from(TRACES_BEHIND_OBJECTS)),
        ("_MaxSteps", settings.reflection.iteration_count),
        ("_FullResolutionFiltering", 0),
        ("_HalfResolution", i32::from(settings.reflection.reflection_quality != SSRResolution::High)),
        ("_HighlightSuppression", i32::from(SUPPRESSES_HIGHLIGHTS)),
    ];
    for (name, value) in whole {
        context.drawing.set(material, name, Value::Int(value));
    }
    let numbers = [
        ("_PixelsPerMeterAtOneMeter", pixels_per_meter(&context.drawing.camera)),
        ("_ScreenEdgeFading", settings.screen_edge_mask.intensity),
        ("_ReflectionBlur", settings.reflection.reflection_blur),
        ("_MaxRayTraceDistance", settings.reflection.max_distance),
        ("_FadeDistance", settings.intensity.fade_distance),
        ("_LayerThickness", settings.reflection.width_modifier),
        ("_SSRMultiplier", settings.intensity.reflection_multiplier),
        ("_FresnelFade", settings.intensity.fresnel_fade),
        ("_FresnelFadePower", settings.intensity.fresnel_fade_power),
    ];
    for (name, value) in numbers {
        context.drawing.set(material, name, Value::Float(value));
    }
}

fn pixels_per_meter(camera: &Camera) -> f32 {
    let half_angle = f64::from(camera.field_of_view) / 180.0 * f64::from(std::f32::consts::PI) * 0.5;
    let half_height = f64::from(half_angle as f32).tan() as f32;
    (f64::from(camera.size[0] as f32) / (-2.0 * f64::from(half_height))) as f32
}

fn times(left: &[f32; 16], right: &[f32; 16]) -> [f32; 16] {
    std::array::from_fn(|place| {
        let (row, column) = (place % 4, place / 4 * 4);
        (0..4).map(|part| f64::from(left[row + part * 4]) * f64::from(right[column + part])).sum::<f64>() as f32
    })
}

fn set_the_view(context: &mut PostProcessingContext, material: &'static str, size: [i32; 2]) {
    let camera = context.drawing.camera;
    let (view, projection) = (camera.world_to_camera, camera.projection);
    let [width, height] = camera.size.map(|side| side as f32);
    let place = |index: usize| f64::from(projection[index]);
    let across = |side: f32, scale: f64| (-2.0 / (f64::from(side) * scale)) as f32;
    let info = [
        across(width, place(0)),
        across(height, place(5)),
        ((1.0 - place(2)) / place(0)) as f32,
        ((1.0 + place(6)) / place(5)) as f32,
    ];
    let clip = if camera.far == f32::INFINITY {
        [camera.near, -1.0, 1.0]
    } else {
        [camera.near * camera.far, camera.near - camera.far, camera.far]
    };
    let [half_width, half_height] = [width / 2.0, height / 2.0];
    let mut to_pixels = [0.0; 16];
    (to_pixels[0], to_pixels[12], to_pixels[5], to_pixels[13]) = (half_width, half_width, half_height, half_height);
    (to_pixels[10], to_pixels[15]) = (1.0, 1.0);
    let drawing = &mut *context.drawing;
    drawing.set_vector(material, "_ReflectionBufferSize", size.map(|side| side as f32));
    drawing.set_vector(material, "_ScreenSize", [width, height]);
    drawing.set_vector(material, "_InvScreenSize", [1.0 / width, 1.0 / height]);
    drawing.set_vector(material, "_ProjInfo", info);
    drawing.set_vector(material, "_CameraClipInfo", clip);
    drawing.set(material, "_ProjectToPixelMatrix", Value::Matrix(times(&to_pixels, &projection)));
    drawing.set(material, "_WorldToCameraMatrix", Value::Matrix(view));
    drawing.set(material, "_CameraToWorldMatrix", Value::Matrix((drawing.natives.inverse)(view)));
}

pub struct ScreenSpaceReflectionComponent;

impl ScreenSpaceReflectionComponent {
    pub fn is_active(context: &PostProcessingContext) -> bool {
        context.profile.screen_space_reflection.enabled && context.is_g_buffer_available() && !*context.interrupted
    }

    pub fn populate_command_buffer(context: &mut PostProcessingContext) {
        let quality = context.profile.screen_space_reflection.settings.reflection.reflection_quality;
        let part = if quality == SSRResolution::High { 1 } else { 2 };
        let size = context.size().map(|side| side / part);
        let material = context.material(SHADER);
        set_the_settings(context, material);
        set_the_view(context, material, size);
        let format = if context.is_hdr() { Format::ArgbHalf } else { Format::Argb32 };
        let level = |index: usize| size.map(|side| side >> index);
        let takes =
            |name, size, filter, format, kind| Later::Takes(Room { name, size, depth: 0, filter, format, kind });
        let own = |name, size, filter| takes(name, size, filter, format, ReadWrite::Default);
        let draws = |from, to, pass: PassIndex| Later::Draws {
            from,
            to: Place::Named(to),
            material: Some(material),
            pass: pass as i32,
        };
        let camera = Place::CameraTarget;
        let mut steps = vec![
            takes("_NormalAndRoughnessTexture", [-1, -1], Filter::Point, Format::Argb32, ReadWrite::Linear),
            takes("_HitPointTexture", size, Filter::Bilinear, Format::ArgbHalf, ReadWrite::Linear),
        ];
        let levels = REFLECTION_TEXTURES.into_iter().enumerate();
        steps.extend(levels.map(|(index, name)| own(name, level(index), Filter::Bilinear)));
        steps.extend([
            own("_FilteredReflections", size, Filter::Point),
            own("_FinalReflectionTexture", size, Filter::Point),
            draws(camera, "_NormalAndRoughnessTexture", PassIndex::BilateralKeyPack),
            draws(camera, "_HitPointTexture", PassIndex::RayTraceStep),
            draws(camera, "_FilteredReflections", PassIndex::HitPointToReflections),
            draws(Place::Named("_FilteredReflections"), REFLECTION_TEXTURES[0], PassIndex::PoissonBlur),
        ]);
        for (index, pair) in REFLECTION_TEXTURES.windows(2).enumerate() {
            steps.extend([
                own("_BlurTexture", level(index + 1), Filter::Bilinear),
                Later::SetsVector("_Axis", [1.0, 0.0, 0.0, 0.0]),
                Later::SetsFloat("_CurrentMipLevel", index as f32),
                draws(Place::Named(pair[0]), "_BlurTexture", PassIndex::Blur),
                Later::SetsVector("_Axis", [0.0, 1.0, 0.0, 0.0]),
                draws(Place::Named("_BlurTexture"), pair[1], PassIndex::Blur),
                Later::GivesBack("_BlurTexture"),
            ]);
        }
        let temporary = Place::Named("_TempTexture");
        steps.extend([
            draws(Place::Named(REFLECTION_TEXTURES[0]), "_FinalReflectionTexture", PassIndex::CompositeSsr),
            own("_TempTexture", context.size(), Filter::Bilinear),
            draws(camera, "_TempTexture", PassIndex::CompositeFinal),
            Later::Draws { from: temporary, to: camera, material: None, pass: -1 },
            Later::GivesBack("_TempTexture"),
        ]);
        context.drawing.calls.extend(steps.into_iter().map(Call::Later));
    }
}

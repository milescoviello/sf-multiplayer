use sf_maps::{Curve, Key, UnityRandom};

use super::ambient_occlusion_model::{AmbientOcclusion, SampleCount};
use super::antialiasing_model::{Antialiasing, FxaaPreset, Method, Taa};
use super::attributes::{GetSetAttribute, MinAttribute, TrackballAttribute};
use super::builtin_debug_views_model::{BuiltinDebugViews, Mode};
use super::color_grading_curve::ColorGradingCurve;
use super::color_grading_model::{Basic, ColorGrading, ColorWheelMode, ColorWheels, Curves, Tonemapper, Tonemapping};
use super::depth_of_field_model::{DepthOfField, KernelSize};
use super::drawing::{Camera, Card, Drawing, FogMode, Format, Natives, RenderSettings, Surface, Texture};
use super::eye_adaptation_model::{EyeAdaptation, EyeAdaptationType};
use super::graphics_utils::{GraphicsUtils, clear_and_blit, supports_dx11};
use super::models::{Bloom, ChromaticAberration, Fog, Grain, MotionBlur, PostProcessingProfile, UserLut};
use super::post_processing_behaviour::PostProcessingBehaviour;
use super::post_processing_context::{MaterialFactory, Time};
use super::screen_space_reflection_model::*;
use super::vignette_model::{self, Vignette};
use super::words::words;
use crate::answers::{Answers, compare, yes};
use crate::dice::Dice;

const FORMATS: [Format; 12] = [
    Format::Argb32,
    Format::ArgbHalf,
    Format::Rgb565,
    Format::Argb4444,
    Format::Argb1555,
    Format::Default,
    Format::Argb2101010,
    Format::DefaultHdr,
    Format::RgHalf,
    Format::RFloat,
    Format::RHalf,
    Format::R8,
];

fn share(dice: &mut Dice) -> f32 {
    dice.roll(17) as f32 / 16.0
}

fn between(dice: &mut Dice, low: f32, high: f32) -> f32 {
    (f64::from(low) + (f64::from(high) - f64::from(low)) * f64::from(share(dice))) as f32
}

fn step(curve: &Curve, time: f32) -> f32 {
    let place = curve.keys.partition_point(|key| key.time <= time);
    curve.keys[place.max(1) - 1].value
}

fn natives() -> Natives {
    Natives {
        evaluate_curve: step,
        gamma_to_linear: |value| value * value,
        linear_to_gamma: |value| value * 0.5,
        inverse: |mut matrix| {
            matrix.reverse();
            matrix
        },
        orthographic: |sides| std::array::from_fn(|place| sides.get(place).copied().unwrap_or(0.0)),
    }
}

fn new_card(dice: &mut Dice) -> (Card, RenderSettings) {
    let formats = FORMATS.into_iter().filter(|_| !dice.one_in(4)).collect();
    let card = Card {
        formats,
        supports_compute_shaders: !dice.one_in(4),
        supports_motion_vectors: !dice.one_in(4),
        is_mobile: dice.one_in(6),
        is_open_gl_es_2: dice.one_in(8),
        is_linear: dice.chance(),
        render_targets: dice.of(&[1, 2, 8]),
        shader_level: dice.of(&[30, 50]),
    };
    let settings = RenderSettings {
        fog: dice.chance(),
        fog_mode: [FogMode::Linear, FogMode::Exponential, FogMode::ExponentialSquared][dice.roll(3) as usize],
        fog_density: share(dice),
        fog_start: between(dice, 0.0, 50.0),
        fog_end: between(dice, 50.0, 300.0),
        fog_color: std::array::from_fn(|_| share(dice)),
    };
    (card, settings)
}

fn picture(drawing: &mut Drawing, size: [i32; 2]) -> Texture {
    drawing.enter(Surface { size, is_there: true, ..Surface::default() })
}

fn new_size(dice: &mut Dice, drawing: &mut Drawing) -> (Texture, Option<Texture>) {
    let size = [dice.of(&[640, 1280, 1921]), dice.of(&[360, 720, 1081])];
    (drawing.camera.size, drawing.screen) = (size, size);
    let source = picture(drawing, size);
    (source, (!dice.one_in(3)).then(|| picture(drawing, size)))
}

fn new_camera(dice: &mut Dice) -> Camera {
    Camera {
        field_of_view: between(dice, 30.0, 90.0),
        near: between(dice, 0.1, 1.0),
        far: if dice.one_in(5) { f32::INFINITY } else { between(dice, 100.0, 1000.0) },
        orthographic_size: between(dice, 5.0, 20.0),
        aspect: between(dice, 1.0, 2.0),
        is_deferred: dice.of(&[false, true]),
        is_hdr: dice.chance(),
        is_orthographic: dice.chance(),
        projection: std::array::from_fn(|_| between(dice, 0.5, 2.0)),
        world_to_camera: std::array::from_fn(|_| between(dice, -2.0, 2.0)),
        rect: std::array::from_fn(|_| share(dice)),
        size: [0; 2],
    }
}

fn new_color(dice: &mut Dice) -> [f32; 4] {
    [share(dice), share(dice), share(dice), between(dice, -1.0, 1.0)]
}

fn new_curve(dice: &mut Dice, can_loop: bool) -> ColorGradingCurve {
    let key = |index: u32, dice: &mut Dice| Key {
        time: index as f32 / 4.0,
        value: share(dice),
        slope_in: 0.0,
        slope_out: 0.0,
    };
    let count = dice.roll(4);
    let keys = (0..count).map(|index| key(index, dice)).collect();
    let zero = share(dice);
    let loops = can_loop && dice.chance();
    ColorGradingCurve::new(Curve { keys }, zero, loops, [0.0, between(dice, 0.5, 1.0)])
}

fn new_picture(dice: &mut Dice, drawing: &mut Drawing) -> Option<Texture> {
    if dice.chance() {
        return None;
    }
    let side = dice.of(&[16, 32]);
    Some(picture(drawing, [side * side, side]))
}

fn change_the_commands(dice: &mut Dice, own: &mut PostProcessingProfile) {
    const MODES: [Mode; 10] = [
        Mode::None,
        Mode::Depth,
        Mode::Normals,
        Mode::MotionVectors,
        Mode::AmbientOcclusion,
        Mode::EyeAdaptation,
        Mode::FocusPlane,
        Mode::PreGradingLog,
        Mode::LogLut,
        Mode::UserLut,
    ];
    own.debug_views.settings = BuiltinDebugViews {
        mode: if dice.chance() { Mode::None } else { MODES[dice.roll(10) as usize] },
        depth_scale: between(dice, 0.1, 1.0),
        source_opacity: share(dice),
        motion_image_opacity: dice.of(&[0.0, 0.5]),
        motion_image_amplitude: dice.of(&[0.0, 16.0]),
        motion_vectors_opacity: dice.of(&[0.0, 1.0]),
        motion_vectors_resolution: 8 + dice.roll(5) as i32,
        motion_vectors_amplitude: dice.of(&[0.0, 64.0]),
    };
    own.ambient_occlusion.settings = AmbientOcclusion {
        intensity: between(dice, 0.0, 4.0),
        radius: share(dice),
        sample_count: dice.of(&[SampleCount::Low, SampleCount::High]),
        downsampling: dice.chance(),
        force_forward_compatibility: dice.chance(),
        ambient_only: dice.chance(),
        high_precision: dice.chance(),
    };
    own.screen_space_reflection.settings = ScreenSpaceReflection {
        reflection: ReflectionSettings {
            blend_type: [SSRReflectionBlendType::PhysicallyBased, SSRReflectionBlendType::Additive]
                [dice.roll(2) as usize],
            reflection_quality: if dice.chance() { SSRResolution::High } else { SSRResolution::Low },
            max_distance: between(dice, 1.0, 300.0),
            iteration_count: 16 + dice.roll(100) as i32,
            step_size: 1 + dice.roll(16) as i32,
            width_modifier: between(dice, 0.0, 10.0),
            reflection_blur: between(dice, 0.0, 8.0),
            reflect_backfaces: dice.chance(),
        },
        intensity: IntensitySettings {
            reflection_multiplier: between(dice, 0.0, 2.0),
            fade_distance: between(dice, 0.0, 1000.0),
            fresnel_fade: share(dice),
            fresnel_fade_power: between(dice, 0.0, 10.0),
        },
        screen_edge_mask: ScreenEdgeMask { intensity: share(dice) },
    };
    own.fog.settings = Fog { exclude_skybox: dice.chance() };
    own.motion_blur.settings = MotionBlur {
        shutter_angle: dice.of(&[0.0, 90.0, 270.0]),
        sample_count: 4 + dice.roll(29) as i32,
        frame_blending: dice.of(&[0.0, 0.3, 1.0]),
    };
}

const PRESETS: [FxaaPreset; 5] = [
    FxaaPreset::ExtremePerformance,
    FxaaPreset::Performance,
    FxaaPreset::Default,
    FxaaPreset::Quality,
    FxaaPreset::ExtremeQuality,
];
const KERNELS: [KernelSize; 4] = [KernelSize::Small, KernelSize::Medium, KernelSize::Large, KernelSize::VeryLarge];

fn change_the_picture(dice: &mut Dice, drawing: &mut Drawing, own: &mut PostProcessingProfile) {
    own.antialiasing.settings = Antialiasing {
        method: [Method::Fxaa, Method::Taa][dice.roll(2) as usize],
        fxaa_preset: PRESETS[dice.roll(5) as usize],
        taa: Taa {
            jitter_spread: share(dice),
            sharpen: between(dice, 0.0, 3.0),
            stationary_blending: share(dice),
            motion_blending: share(dice),
        },
    };
    own.eye_adaptation.settings = EyeAdaptation {
        low_percent: between(dice, 0.0, 110.0),
        high_percent: between(dice, 0.0, 110.0),
        min_luminance: between(dice, -8.0, 0.0),
        max_luminance: between(dice, 0.0, 8.0),
        key_value: share(dice),
        dynamic_key_value: dice.chance(),
        adaptation_type: [EyeAdaptationType::Progressive, EyeAdaptationType::Fixed][dice.roll(2) as usize],
        speed_up: between(dice, 0.0, 4.0),
        speed_down: between(dice, 0.0, 4.0),
        log_min: -1 - dice.roll(16) as i32,
        log_max: 1 + dice.roll(16) as i32,
    };
    own.depth_of_field.settings = DepthOfField {
        focus_distance: between(dice, 0.1, 20.0),
        aperture: between(dice, 0.05, 32.0),
        focal_length: between(dice, 1.0, 300.0),
        use_camera_fov: dice.chance(),
        kernel_size: KERNELS[dice.roll(4) as usize],
    };
    own.bloom.settings = Bloom {
        intensity: between(dice, 0.0, 2.0),
        threshold: between(dice, 0.0, 2.0),
        soft_knee: share(dice),
        radius: between(dice, 1.0, 7.0),
        anti_flicker: dice.chance(),
        lens_dirt: new_picture(dice, drawing),
        lens_dirt_intensity: dice.of(&[0.0, 3.0]),
    };
    own.chromatic_aberration.settings =
        ChromaticAberration { spectral_texture: new_picture(dice, drawing), intensity: share(dice) };
    own.user_lut.settings = UserLut { lut: new_picture(dice, drawing), contribution: share(dice) };
    own.grain.settings = Grain {
        colored: dice.chance(),
        intensity: share(dice),
        size: between(dice, 0.3, 3.0),
        luminance_contribution: share(dice),
    };
    own.vignette.settings = Vignette {
        mode: [vignette_model::Mode::Classic, vignette_model::Mode::Masked][dice.roll(2) as usize],
        color: new_color(dice),
        center: [share(dice), share(dice)],
        intensity: share(dice),
        smoothness: share(dice),
        roundness: share(dice),
        mask: new_picture(dice, drawing),
        opacity: share(dice),
        rounded: dice.chance(),
    };
}

fn change_the_colors(dice: &mut Dice, own: &mut PostProcessingProfile) {
    let settings = ColorGrading {
        tonemapping: Tonemapping {
            tonemapper: [Tonemapper::None, Tonemapper::Aces, Tonemapper::Neutral][dice.roll(3) as usize],
            neutral_black_in: between(dice, -0.1, 0.1),
            neutral_white_in: between(dice, 1.0, 20.0),
            neutral_black_out: between(dice, -0.09, 0.1),
            neutral_white_out: between(dice, 1.0, 19.0),
            neutral_white_level: between(dice, 0.1, 20.0),
            neutral_white_clip: between(dice, 1.0, 10.0),
        },
        basic: Basic {
            post_exposure: between(dice, -3.0, 3.0),
            temperature: between(dice, -100.0, 100.0),
            tint: between(dice, -100.0, 100.0),
            hue_shift: between(dice, -180.0, 180.0),
            saturation: between(dice, 0.0, 2.0),
            contrast: between(dice, 0.0, 2.0),
        },
        channel_mixer: std::array::from_fn(|_| std::array::from_fn(|_| share(dice))),
        color_wheels: ColorWheels {
            mode: ColorWheelMode::Linear,
            slope: new_color(dice),
            power: new_color(dice),
            offset: new_color(dice),
            lift: new_color(dice),
            gamma: new_color(dice),
            gain: new_color(dice),
        },
        curves: Curves {
            master: new_curve(dice, false),
            red: new_curve(dice, false),
            green: new_curve(dice, false),
            blue: new_curve(dice, false),
            hue_by_hue: new_curve(dice, true),
            saturation_by_hue: new_curve(dice, true),
            saturation_by_saturation: new_curve(dice, false),
            saturation_by_luminance: new_curve(dice, false),
        },
    };
    own.color_grading.set(settings);
}

fn switch_all(own: &mut PostProcessingProfile, mut is_on: impl FnMut() -> bool) {
    own.debug_views.enabled = is_on();
    own.fog.enabled = is_on();
    own.antialiasing.enabled = is_on();
    own.ambient_occlusion.enabled = is_on();
    own.screen_space_reflection.enabled = is_on();
    own.depth_of_field.enabled = is_on();
    own.motion_blur.enabled = is_on();
    own.eye_adaptation.enabled = is_on();
    own.bloom.enabled = is_on();
    own.color_grading.enable(is_on());
    own.user_lut.enabled = is_on();
    own.chromatic_aberration.enabled = is_on();
    own.grain.enabled = is_on();
    own.vignette.enabled = is_on();
    own.dithering.enabled = is_on();
}

fn reset(own: &mut PostProcessingProfile, index: u32) {
    match index {
        0 => own.debug_views.reset(),
        1 => own.fog.reset(),
        2 => own.antialiasing.reset(),
        3 => own.ambient_occlusion.reset(),
        4 => own.screen_space_reflection.reset(),
        5 => own.depth_of_field.reset(),
        6 => own.motion_blur.reset(),
        7 => own.eye_adaptation.reset(),
        8 => own.bloom.reset(),
        9 => own.color_grading.reset(),
        10 => own.user_lut.reset(),
        11 => own.chromatic_aberration.reset(),
        12 => own.grain.reset(),
        13 => own.vignette.reset(),
        _ => own.dithering.reset(),
    }
}

fn change(dice: &mut Dice, drawing: &mut Drawing, own: &mut PostProcessingProfile) {
    let often = dice.of(&[2, 4]);
    switch_all(own, || dice.one_in(often));
    if dice.one_in(3) {
        change_the_commands(dice, own);
    }
    if dice.one_in(3) {
        change_the_picture(dice, drawing, own);
    }
    if dice.one_in(3) {
        change_the_colors(dice, own);
    }
    if dice.one_in(6) {
        reset(own, dice.roll(15));
    }
}

fn shake([x, y]: [f32; 2]) -> [f32; 16] {
    let mut matrix = glam::Mat4::IDENTITY.to_cols_array();
    (matrix[12], matrix[13]) = (x, y);
    matrix
}

fn tell(drawing: &mut Drawing, answers: &mut Answers) {
    for call in std::mem::take(&mut drawing.calls) {
        answers.say(words(drawing, &call));
    }
}

fn of(profiles: &mut [PostProcessingProfile; 2], index: Option<usize>) -> Option<&mut PostProcessingProfile> {
    index.map(|index| &mut profiles[index])
}

fn play(dice: &mut Dice, answers: &mut Answers) {
    let mut random = UnityRandom::new(dice.roll(1_000_000) as i32);
    let (card, settings) = new_card(dice);
    let camera = new_camera(dice);
    let mut drawing = Drawing::new(natives(), card, camera, settings, [0; 2]);
    let mut targets = new_size(dice, &mut drawing);
    let mut utils = GraphicsUtils::default();
    let mut profiles = [0, 1].map(|instance| PostProcessingProfile { instance, ..PostProcessingProfile::default() });
    let mut own = PostProcessingBehaviour::default();
    let (mut current, mut seen) = (Some(0), None);
    let mut time = Time { frame_count: 1, ..Time::default() };
    for frame in 0..8 {
        time.time += dice.of(&[1.0, 2.0, 3.0]) / 64.0;
        time.realtime_since_startup += 1.0 / 64.0;
        time.frame_count += i32::from(!dice.one_in(5));
        answers.say(format_args!("frame {frame}"));
        if dice.one_in(6) {
            current = dice.of(&[None, Some(0), Some(1)]);
        }
        if dice.chance()
            && let Some(current) = current
        {
            change(dice, &mut drawing, &mut profiles[current]);
        }
        if dice.one_in(6) {
            targets = new_size(dice, &mut drawing);
        }
        if dice.one_in(8) {
            drawing.lose_everything();
        }
        if dice.one_in(8) {
            own.reset_temporal_effects(&mut drawing);
        }
        if dice.one_in(8) {
            own.jittered_matrix = dice.chance().then_some(shake);
        }
        if dice.one_in(8) {
            let profile = of(&mut profiles, current.and(seen));
            own.on_disable(&mut drawing, profile, &mut utils, time);
            own.on_enable();
            seen = None;
        }
        seen = current.or(seen);
        own.on_pre_cull(&mut drawing, of(&mut profiles, current), time);
        own.on_pre_render(&mut drawing, of(&mut profiles, current), &mut utils, time);
        own.on_render_image((&mut drawing, of(&mut profiles, current)), &mut utils, time, targets, || {
            [(); 2].map(|()| random.value())
        });
        own.on_post_render(&mut drawing, of(&mut profiles, current), time);
        let is_repaint = !dice.one_in(4);
        own.on_gui(&mut drawing, of(&mut profiles, current), is_repaint);
        tell(&mut drawing, answers);
        drawing.end_of_frame();
        utils.end_of_frame();
    }
}

#[test]
fn the_effects_ask_the_engine_for_what_the_game_asks() {
    compare("PostProcessingBehaviour", play);
}

#[test]
fn the_helpers_draw_and_convert_as_in_the_game() {
    compare("GraphicsUtils", |dice, answers| {
        let (card, settings) = new_card(dice);
        let camera = new_camera(dice);
        let mut drawing = Drawing::new(natives(), card, camera, settings, [0; 2]);
        let (source, target) = new_size(dice, &mut drawing);
        answers.say(format_args!("dx11 {}", yes(supports_dx11(&drawing))));
        if dice.chance() {
            drawing.draw_into(Some(source));
        }
        let material = MaterialFactory::default().get(&mut drawing, "Blit");
        let from = (!dice.one_in(3)).then_some(source);
        let pass = dice.roll(4) as i32;
        clear_and_blit(&mut drawing, from, target, (material, pass), dice.chance());
        dice.chance();
        tell(&mut drawing, answers);
        let mut bloom = Bloom { threshold: between(dice, 0.0, 2.0), ..Bloom::default() };
        answers.say(format_args!("threshold {:08x}", bloom.threshold_linear(natives()).to_bits()));
        bloom.set_threshold_linear(natives(), between(dice, 0.0, 2.0));
        answers.say(format_args!("threshold {:08x}", bloom.threshold.to_bits()));
        let name = dice.of(&["enabled", "GetLiftValue"]);
        let (field, least) = (GetSetAttribute::new(name), MinAttribute::new(between(dice, 0.0, 1.0)));
        let method = TrackballAttribute::new(name).method;
        answers.say(format_args!("{} {} {:08x} {method} 0", field.name, yes(field.dirty), least.min.to_bits()));
    });
}

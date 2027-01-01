use sf_maps::draw::{ColorGrading as StoredGrading, ColorGradingCurve as StoredCurve, PostProcessingProfile as Stored};

use super::antialiasing_model::FxaaPreset;
use super::color_grading_curve::ColorGradingCurve;
use super::color_grading_model::{
    Basic, ColorGrading, ColorGradingModel, ColorWheelMode, ColorWheels, Curves, Tonemapper, Tonemapping,
};
use super::depth_of_field_model::{DepthOfField, KernelSize};
use super::drawing::Texture;
use super::models::{Bloom, ChromaticAberration, PostProcessingModel, PostProcessingProfile};
use super::vignette_model::Vignette;

const FXAA_PRESETS: [FxaaPreset; 5] = [
    FxaaPreset::ExtremePerformance,
    FxaaPreset::Performance,
    FxaaPreset::Default,
    FxaaPreset::Quality,
    FxaaPreset::ExtremeQuality,
];

const KERNEL_SIZES: [KernelSize; 4] = [KernelSize::Small, KernelSize::Medium, KernelSize::Large, KernelSize::VeryLarge];

fn enabled<Settings>(settings: Settings) -> PostProcessingModel<Settings> {
    PostProcessingModel { enabled: true, settings }
}

fn curve(stored: &StoredCurve) -> ColorGradingCurve {
    ColorGradingCurve::new(stored.curve.clone(), stored.zero_value, stored.loops, [0.0, 1.0])
}

fn grading(stored: &StoredGrading) -> ColorGradingModel {
    let (tones, curves) = (&stored.tonemapping, &stored.curves);
    let mut model = ColorGradingModel::default();
    model.enable(true);
    model.set(ColorGrading {
        tonemapping: Tonemapping {
            tonemapper: Tonemapper::Neutral,
            neutral_black_in: tones.black_in,
            neutral_white_in: tones.white_in,
            neutral_black_out: tones.black_out,
            neutral_white_out: tones.white_out,
            neutral_white_level: tones.white_level,
            neutral_white_clip: tones.white_clip,
        },
        basic: Basic {
            post_exposure: stored.post_exposure,
            temperature: stored.temperature,
            tint: stored.tint,
            hue_shift: stored.hue_shift,
            saturation: stored.saturation,
            contrast: stored.contrast,
        },
        channel_mixer: stored.channel_mixer,
        color_wheels: ColorWheels {
            mode: ColorWheelMode::default(),
            slope: stored.slope,
            power: stored.power,
            offset: stored.offset,
            lift: stored.lift,
            gamma: stored.gamma,
            gain: stored.gain,
        },
        curves: Curves {
            master: curve(&curves.master),
            red: curve(&curves.red),
            green: curve(&curves.green),
            blue: curve(&curves.blue),
            hue_by_hue: curve(&curves.hue_by_hue),
            saturation_by_hue: curve(&curves.saturation_by_hue),
            saturation_by_saturation: curve(&curves.saturation_by_saturation),
            saturation_by_luminance: curve(&curves.saturation_by_luminance),
        },
    });
    model
}

pub fn profile(stored: &Stored, spectral_texture: Option<Texture>) -> PostProcessingProfile {
    let mut profile = PostProcessingProfile {
        bloom: enabled(Bloom {
            intensity: stored.bloom.intensity,
            threshold: stored.bloom.threshold,
            soft_knee: stored.bloom.soft_knee,
            radius: stored.bloom.radius,
            lens_dirt_intensity: 0.0,
            ..Bloom::default()
        }),
        color_grading: grading(&stored.color_grading),
        ..PostProcessingProfile::default()
    };
    profile.antialiasing.enabled = stored.antialiasing.is_some();
    let preset = stored.antialiasing.and_then(|preset| FXAA_PRESETS.get(preset));
    profile.antialiasing.settings.fxaa_preset = preset.copied().unwrap_or_default();
    profile.dithering.enabled = stored.dithering;
    if let Some(own) = stored.chromatic_aberration {
        profile.chromatic_aberration = enabled(ChromaticAberration { spectral_texture, intensity: own.intensity });
    }
    if let Some(own) = stored.vignette {
        profile.vignette = enabled(Vignette {
            color: own.color,
            center: own.center,
            intensity: own.intensity,
            smoothness: own.smoothness,
            roundness: own.roundness,
            rounded: own.is_round,
            ..Vignette::default()
        });
    }
    if let Some(own) = stored.depth_of_field {
        profile.depth_of_field = enabled(DepthOfField {
            focus_distance: own.focus_distance,
            aperture: own.aperture,
            focal_length: own.focal_length,
            use_camera_fov: own.uses_camera_fov,
            kernel_size: KERNEL_SIZES.get(own.kernel_size).copied().unwrap_or_default(),
        });
    }
    profile
}

#[cfg(test)]
mod tests {
    use sf_maps::draw::DepthOfField as StoredBlur;

    use super::{DepthOfField, KernelSize, Stored, profile};

    #[test]
    fn the_profile_of_the_pause_blurs_as_it_is_stored() {
        let blur = StoredBlur {
            focus_distance: 0.1,
            aperture: 5.6,
            focal_length: 50.0,
            uses_camera_fov: false,
            kernel_size: 3,
        };
        let blurred = profile(&Stored { depth_of_field: Some(blur), ..Stored::default() }, None).depth_of_field;
        assert!(blurred.enabled);
        let same = DepthOfField { focus_distance: 0.1, kernel_size: KernelSize::VeryLarge, ..DepthOfField::default() };
        assert_eq!(blurred.settings, same);
        assert!(!profile(&Stored::default(), None).depth_of_field.enabled);
    }
}

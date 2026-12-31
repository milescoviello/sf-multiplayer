use sf_maps::{Curve, Key};

use super::color_grading_curve::ColorGradingCurve;
use super::drawing::Texture;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tonemapper {
    None,
    Aces,
    #[default]
    Neutral,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tonemapping {
    pub tonemapper: Tonemapper,
    pub neutral_black_in: f32,
    pub neutral_white_in: f32,
    pub neutral_black_out: f32,
    pub neutral_white_out: f32,
    pub neutral_white_level: f32,
    pub neutral_white_clip: f32,
}

impl Default for Tonemapping {
    fn default() -> Self {
        Self {
            tonemapper: Tonemapper::Neutral,
            neutral_black_in: 0.02,
            neutral_white_in: 10.0,
            neutral_black_out: 0.0,
            neutral_white_out: 10.0,
            neutral_white_level: 5.3,
            neutral_white_clip: 10.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Basic {
    pub post_exposure: f32,
    pub temperature: f32,
    pub tint: f32,
    pub hue_shift: f32,
    pub saturation: f32,
    pub contrast: f32,
}

impl Default for Basic {
    fn default() -> Self {
        Self { post_exposure: 0.0, temperature: 0.0, tint: 0.0, hue_shift: 0.0, saturation: 1.0, contrast: 1.0 }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ColorWheelMode {
    Linear,
    #[default]
    Log,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ColorWheels {
    pub mode: ColorWheelMode,
    pub slope: [f32; 4],
    pub power: [f32; 4],
    pub offset: [f32; 4],
    pub lift: [f32; 4],
    pub gamma: [f32; 4],
    pub gain: [f32; 4],
}

#[derive(Clone, Debug)]
pub struct Curves {
    pub master: ColorGradingCurve,
    pub red: ColorGradingCurve,
    pub green: ColorGradingCurve,
    pub blue: ColorGradingCurve,
    pub hue_by_hue: ColorGradingCurve,
    pub saturation_by_hue: ColorGradingCurve,
    pub saturation_by_saturation: ColorGradingCurve,
    pub saturation_by_luminance: ColorGradingCurve,
}

impl Default for Curves {
    fn default() -> Self {
        const WHOLE: [f32; 2] = [0.0, 1.0];
        let end = |at: f32| Key { time: at, value: at, slope_in: 1.0, slope_out: 1.0 };
        let straight = || ColorGradingCurve::new(Curve { keys: vec![end(0.0), end(1.0)] }, 0.0, false, WHOLE);
        let empty = |loops| ColorGradingCurve::new(Curve::default(), 0.5, loops, WHOLE);
        Self {
            master: straight(),
            red: straight(),
            green: straight(),
            blue: straight(),
            hue_by_hue: empty(true),
            saturation_by_hue: empty(true),
            saturation_by_saturation: empty(false),
            saturation_by_luminance: empty(false),
        }
    }
}

#[derive(Clone, Debug)]
pub struct ColorGrading {
    pub tonemapping: Tonemapping,
    pub basic: Basic,
    pub channel_mixer: [[f32; 3]; 3],
    pub color_wheels: ColorWheels,
    pub curves: Curves,
}

impl Default for ColorGrading {
    fn default() -> Self {
        Self {
            tonemapping: Tonemapping::default(),
            basic: Basic::default(),
            channel_mixer: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            color_wheels: ColorWheels::default(),
            curves: Curves::default(),
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct ColorGradingModel {
    is_enabled: bool,
    pub(super) settings: ColorGrading,
    pub(super) is_dirty: bool,
    pub(super) baked_lut: Option<Texture>,
}

impl ColorGradingModel {
    pub fn is_enabled(&self) -> bool {
        self.is_enabled
    }

    pub fn enable(&mut self, is_enabled: bool) {
        self.is_enabled = is_enabled;
        if is_enabled {
            self.on_validate();
        }
    }

    pub fn set(&mut self, settings: ColorGrading) {
        self.settings = settings;
        self.on_validate();
    }

    pub fn reset(&mut self) {
        self.set(ColorGrading::default());
    }

    pub fn on_validate(&mut self) {
        self.is_dirty = true;
    }
}

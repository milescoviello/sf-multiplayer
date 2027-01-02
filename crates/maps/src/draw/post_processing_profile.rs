use super::Art;
use crate::extract::hierarchy::Hierarchy;
use crate::extract::{EDITOR_SCENE, MAIN_SCENE};
use crate::managed::{Record, Value};
use crate::model::Curve;
use crate::unity::{Pointer, Result, fail};

const MAIN_CAMERA: &str = "RigidCam/Main Camera";
const MENU_CAMERA: &str = "GameManagement/Camera_Pause";
const EFFECTS: &str = "PostProcessingBehaviour";

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Bloom {
    pub intensity: f32,
    pub threshold: f32,
    pub soft_knee: f32,
    pub radius: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Tonemapping {
    pub black_in: f32,
    pub white_in: f32,
    pub black_out: f32,
    pub white_out: f32,
    pub white_level: f32,
    pub white_clip: f32,
}

#[derive(Clone, Debug, Default)]
pub struct ColorGradingCurve {
    pub curve: Curve,
    pub loops: bool,
    pub zero_value: f32,
}

#[derive(Clone, Debug, Default)]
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

#[derive(Clone, Debug, Default)]
pub struct ColorGrading {
    pub tonemapping: Tonemapping,
    pub post_exposure: f32,
    pub temperature: f32,
    pub tint: f32,
    pub hue_shift: f32,
    pub saturation: f32,
    pub contrast: f32,
    pub channel_mixer: [[f32; 3]; 3],
    pub slope: [f32; 4],
    pub power: [f32; 4],
    pub offset: [f32; 4],
    pub lift: [f32; 4],
    pub gamma: [f32; 4],
    pub gain: [f32; 4],
    pub curves: Curves,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ChromaticAberration {
    pub intensity: f32,
    pub spectrum: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vignette {
    pub color: [f32; 4],
    pub center: [f32; 2],
    pub intensity: f32,
    pub smoothness: f32,
    pub roundness: f32,
    pub is_round: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DepthOfField {
    pub focus_distance: f32,
    pub aperture: f32,
    pub focal_length: f32,
    pub uses_camera_fov: bool,
    pub kernel_size: usize,
}

#[derive(Clone, Debug, Default)]
pub struct PostProcessingProfile {
    pub antialiasing: Option<usize>,
    pub dithering: bool,
    pub bloom: Bloom,
    pub color_grading: ColorGrading,
    pub chromatic_aberration: Option<ChromaticAberration>,
    pub vignette: Option<Vignette>,
    pub depth_of_field: Option<DepthOfField>,
}

fn inside<'a>(record: &'a Record, path: &[&str]) -> Result<&'a Record> {
    path.iter().try_fold(record, |record, name| match record.get(name)? {
        Value::Record(inner) => Ok(inner),
        _ => fail(format!("{name} has no settings inside")),
    })
}

fn enabled<'a>(profile: &'a Record, effect: &str) -> Result<Option<&'a Record>> {
    let model = inside(profile, &[effect])?;
    Ok(if model.flag("m_Enabled")? { Some(inside(model, &["m_Settings"])?) } else { None })
}

fn bloom(settings: &Record) -> Result<Bloom> {
    let settings = inside(settings, &["bloom"])?;
    Ok(Bloom {
        intensity: settings.number("intensity")?,
        threshold: settings.number("threshold")?,
        soft_knee: settings.number("softKnee")?,
        radius: settings.number("radius")?,
    })
}

fn curve(settings: &Record, name: &str) -> Result<ColorGradingCurve> {
    let settings = inside(settings, &["curves", name])?;
    let read = ColorGradingCurve {
        curve: settings.curve("curve")?.clone(),
        loops: settings.flag("m_Loop")?,
        zero_value: settings.number("m_ZeroValue")?,
    };
    if read.loops && read.curve.keys.len() > 1 {
        return fail(format!("the color curve {name} goes in a circle"));
    }
    Ok(read)
}

fn curves(settings: &Record) -> Result<Curves> {
    Ok(Curves {
        master: curve(settings, "master")?,
        red: curve(settings, "red")?,
        green: curve(settings, "green")?,
        blue: curve(settings, "blue")?,
        hue_by_hue: curve(settings, "hueVShue")?,
        saturation_by_hue: curve(settings, "hueVSsat")?,
        saturation_by_saturation: curve(settings, "satVSsat")?,
        saturation_by_luminance: curve(settings, "lumVSsat")?,
    })
}

fn grading(settings: &Record) -> Result<ColorGrading> {
    const NEUTRAL: i64 = 2;
    let (basic, tones) = (inside(settings, &["basic"])?, inside(settings, &["tonemapping"])?);
    if tones.integer("tonemapper")? != NEUTRAL {
        return fail("the camera maps its tones in an unknown way");
    }
    let (linear, log) = (inside(settings, &["colorWheels", "linear"])?, inside(settings, &["colorWheels", "log"])?);
    let mixer = inside(settings, &["channelMixer"])?;
    Ok(ColorGrading {
        tonemapping: Tonemapping {
            black_in: tones.number("neutralBlackIn")?,
            white_in: tones.number("neutralWhiteIn")?,
            black_out: tones.number("neutralBlackOut")?,
            white_out: tones.number("neutralWhiteOut")?,
            white_level: tones.number("neutralWhiteLevel")?,
            white_clip: tones.number("neutralWhiteClip")?,
        },
        post_exposure: basic.number("postExposure")?,
        temperature: basic.number("temperature")?,
        tint: basic.number("tint")?,
        hue_shift: basic.number("hueShift")?,
        saturation: basic.number("saturation")?,
        contrast: basic.number("contrast")?,
        channel_mixer: [mixer.vector("red")?, mixer.vector("green")?, mixer.vector("blue")?],
        slope: log.vector("slope")?,
        power: log.vector("power")?,
        offset: log.vector("offset")?,
        lift: linear.vector("lift")?,
        gamma: linear.vector("gamma")?,
        gain: linear.vector("gain")?,
        curves: curves(settings)?,
    })
}

fn fxaa_preset(settings: &Record) -> Result<usize> {
    const FXAA: i64 = 0;
    if settings.integer("method")? != FXAA {
        return fail("the camera smooths edges in an unknown way");
    }
    Ok(inside(settings, &["fxaaSettings"])?.integer("preset")? as usize)
}

fn vignette(settings: &Record) -> Result<Vignette> {
    const CLASSIC: i64 = 0;
    if settings.integer("mode")? != CLASSIC {
        return fail("the camera has an unknown kind of vignette");
    }
    Ok(Vignette {
        color: settings.vector("color")?,
        center: settings.vector("center")?,
        intensity: settings.number("intensity")?,
        smoothness: settings.number("smoothness")?,
        roundness: settings.number("roundness")?,
        is_round: settings.flag("rounded")?,
    })
}

fn depth_of_field(settings: &Record) -> Result<DepthOfField> {
    Ok(DepthOfField {
        focus_distance: settings.number("focusDistance")?,
        aperture: settings.number("aperture")?,
        focal_length: settings.number("focalLength")?,
        uses_camera_fov: settings.flag("useCameraFov")?,
        kernel_size: settings.integer("kernelSize")? as usize,
    })
}

impl Art {
    pub fn main_camera_profile(&mut self) -> Result<PostProcessingProfile> {
        self.effects_of(MAIN_CAMERA)
    }

    pub fn menu_camera_profile(&mut self) -> Result<PostProcessingProfile> {
        self.effects_of(MENU_CAMERA)
    }

    pub fn editor_camera_profiles(&mut self) -> Result<[PostProcessingProfile; 3]> {
        let main = self.effects_in(EDITOR_SCENE, "Cameras/Main Camera")?;
        let pause = self.effects_in(EDITOR_SCENE, "Cameras/Camera_Pause")?;
        Ok([main, pause, self.effects_in(EDITOR_SCENE, "Cameras/ScreenshotCamera")?])
    }

    fn effects_of(&mut self, camera: &str) -> Result<PostProcessingProfile> {
        self.effects_in(MAIN_SCENE, camera)
    }

    fn effects_in(&mut self, scene: &str, camera: &str) -> Result<PostProcessingProfile> {
        let camera = Hierarchy::scene(&self.files, scene)?.branch(&self.files, camera)?;
        let Some(script) = camera.script(0, EFFECTS) else { return fail("a camera without effects") };
        let settings = self.settings.read(&self.files, &script.at)?.values;
        let Value::Reference(profile) = settings.get("profile")? else { return fail("a camera without a profile") };
        let Some(profile) = self.files.follow(&script.at, *profile)? else { return fail("a camera without a profile") };
        self.profile_at(&profile)
    }

    pub(super) fn profile_at(&mut self, at: &Pointer) -> Result<PostProcessingProfile> {
        let profile = self.settings.read(&self.files, at)?.values;
        let (Some(glow), Some(colors)) = (enabled(&profile, "bloom")?, enabled(&profile, "colorGrading")?) else {
            return fail("a camera without bloom or color grading");
        };
        let chromatic_aberration = match enabled(&profile, "chromaticAberration")? {
            Some(settings) => {
                let Value::Reference(spectrum) = settings.get("spectralTexture")? else { return fail("no spectrum") };
                let spectrum = self.image(at, *spectrum)?;
                Some(ChromaticAberration { intensity: settings.number("intensity")?, spectrum })
            }
            None => None,
        };
        Ok(PostProcessingProfile {
            antialiasing: enabled(&profile, "antialiasing")?.map(fxaa_preset).transpose()?,
            dithering: enabled(&profile, "dithering")?.is_some(),
            bloom: bloom(glow)?,
            color_grading: grading(colors)?,
            chromatic_aberration,
            vignette: enabled(&profile, "vignette")?.map(vignette).transpose()?,
            depth_of_field: enabled(&profile, "depthOfField")?.map(depth_of_field).transpose()?,
        })
    }
}

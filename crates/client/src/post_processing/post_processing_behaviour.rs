use super::ambient_occlusion_component::AmbientOcclusionComponent;
use super::bloom_component as bloom;
use super::builtin_debug_views_component::{self as debug_views, BuiltinDebugViewsComponent};
use super::builtin_debug_views_model::Mode;
use super::chromatic_aberration_component::{self as chromatic_aberration, ChromaticAberrationComponent};
use super::color_grading_component::{self as color_grading, ColorGradingComponent};
use super::depth_of_field_component::{self as depth_of_field, DepthOfFieldComponent, Smoothing};
use super::dithering_component::{self as dithering, DitheringComponent};
use super::drawing::{Call, CameraEvent, Drawing, Later, Texture, Value};
use super::eye_adaptation_component::{self as eye_adaptation, EyeAdaptationComponent};
use super::fog_component as fog;
use super::fxaa_component as fxaa;
use super::grain_component::{self as grain, GrainComponent};
use super::graphics_utils::GraphicsUtils;
use super::models::PostProcessingProfile;
use super::motion_blur_component::MotionBlurComponent;
use super::post_processing_context::{MaterialFactory, PostProcessingContext, RenderTextureFactory, Time};
use super::screen_space_reflection_component::{self as screen_space_reflection, ScreenSpaceReflectionComponent};
use super::slots::Slots;
use super::taa_component::TaaComponent;
use super::user_lut_component as user_lut;
use super::vignette_component as vignette;
use super::{DEPTH, MOTION_VECTORS};

pub const UBER_SHADER: &str = "Uber_Shader";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Component {
    DebugViews,
    AmbientOcclusion,
    ScreenSpaceReflection,
    Fog,
    MotionBlur,
    Taa,
    EyeAdaptation,
    DepthOfField,
    Bloom,
    ChromaticAberration,
    ColorGrading,
    UserLut,
    Grain,
    Vignette,
    Dithering,
    Fxaa,
}

const COMPONENTS: [Component; 16] = [
    Component::DebugViews,
    Component::AmbientOcclusion,
    Component::ScreenSpaceReflection,
    Component::Fog,
    Component::MotionBlur,
    Component::Taa,
    Component::EyeAdaptation,
    Component::DepthOfField,
    Component::Bloom,
    Component::ChromaticAberration,
    Component::ColorGrading,
    Component::UserLut,
    Component::Grain,
    Component::Vignette,
    Component::Dithering,
    Component::Fxaa,
];

const WITH_COMMANDS: [Component; 4] =
    [Component::DebugViews, Component::AmbientOcclusion, Component::ScreenSpaceReflection, Component::Fog];

#[derive(Clone, Debug, Default)]
struct Effects {
    debug_views: BuiltinDebugViewsComponent,
    motion_blur: MotionBlurComponent,
    taa: TaaComponent,
    eye_adaptation: EyeAdaptationComponent,
    depth_of_field: DepthOfFieldComponent,
    chromatic_aberration: ChromaticAberrationComponent,
    color_grading: ColorGradingComponent,
    grain: GrainComponent,
    dithering: DitheringComponent,
}

#[derive(Clone, Debug, Default)]
pub struct PostProcessingBehaviour {
    effects: Effects,
    states: [bool; COMPONENTS.len()],
    command_buffers: Slots<(Component, CameraEvent)>,
    material_factory: MaterialFactory,
    render_texture_factory: RenderTextureFactory,
    interrupted: bool,
    has_a_camera: bool,
    previous_profile: Option<i32>,
    pub jittered_matrix: Option<fn([f32; 2]) -> [f32; 16]>,
}

fn is_enabled(profile: &PostProcessingProfile, component: Component) -> bool {
    match component {
        Component::DebugViews => profile.debug_views.enabled,
        Component::AmbientOcclusion => profile.ambient_occlusion.enabled,
        Component::ScreenSpaceReflection => profile.screen_space_reflection.enabled,
        Component::Fog => profile.fog.enabled,
        Component::MotionBlur => profile.motion_blur.enabled,
        Component::Taa | Component::Fxaa => profile.antialiasing.enabled,
        Component::EyeAdaptation => profile.eye_adaptation.enabled,
        Component::DepthOfField => profile.depth_of_field.enabled,
        Component::Bloom => profile.bloom.enabled,
        Component::ChromaticAberration => profile.chromatic_aberration.enabled,
        Component::ColorGrading => profile.color_grading.is_enabled(),
        Component::UserLut => profile.user_lut.enabled,
        Component::Grain => profile.grain.enabled,
        Component::Vignette => profile.vignette.enabled,
        Component::Dithering => profile.dithering.enabled,
    }
}

impl Effects {
    fn is_active(&mut self, context: &PostProcessingContext, component: Component) -> bool {
        match component {
            Component::DebugViews => debug_views::is_active(context),
            Component::AmbientOcclusion => AmbientOcclusionComponent::is_active(context),
            Component::ScreenSpaceReflection => ScreenSpaceReflectionComponent::is_active(context),
            Component::Fog => fog::is_active(context),
            Component::MotionBlur => self.motion_blur.is_active(context),
            Component::Taa => TaaComponent::is_active(context),
            Component::EyeAdaptation => eye_adaptation::is_active(context),
            Component::DepthOfField => depth_of_field::is_active(context),
            Component::Bloom => bloom::is_active(context),
            Component::ChromaticAberration => chromatic_aberration::is_active(context),
            Component::ColorGrading => color_grading::is_active(context),
            Component::UserLut => user_lut::is_active(context),
            Component::Grain => grain::is_active(context),
            Component::Vignette => vignette::is_active(context),
            Component::Dithering => dithering::is_active(context),
            Component::Fxaa => fxaa::is_active(context),
        }
    }

    fn on_enable(&mut self, component: Component) {
        match component {
            Component::MotionBlur => self.motion_blur.on_enable(),
            Component::EyeAdaptation => self.eye_adaptation.on_enable(),
            _ => {}
        }
    }

    fn on_disable(&mut self, context: &mut PostProcessingContext, component: Component) {
        match component {
            Component::DebugViews => self.debug_views.on_disable(),
            Component::MotionBlur => self.motion_blur.on_disable(context.drawing),
            Component::Taa => self.taa.on_disable(context),
            Component::EyeAdaptation => self.eye_adaptation.on_disable(context.drawing),
            Component::DepthOfField => self.depth_of_field.on_disable(context.drawing),
            Component::ChromaticAberration => self.chromatic_aberration.on_disable(context.drawing),
            Component::ColorGrading => self.color_grading.on_disable(context),
            Component::Grain => self.grain.on_disable(context.drawing),
            Component::Dithering => self.dithering.on_disable(),
            _ => {}
        }
    }

    fn populate(&mut self, context: &mut PostProcessingContext, utils: &mut GraphicsUtils, component: Component) {
        match component {
            Component::DebugViews => self.debug_views.populate_command_buffer(context),
            Component::AmbientOcclusion => AmbientOcclusionComponent::populate_command_buffer(context, utils),
            Component::ScreenSpaceReflection => ScreenSpaceReflectionComponent::populate_command_buffer(context),
            Component::Fog => fog::populate_command_buffer(context),
            Component::MotionBlur => self.motion_blur.populate_command_buffer(context, utils),
            _ => {}
        }
    }

    fn try_prepare(
        &mut self,
        context: &mut PostProcessingContext,
        noise: &mut impl FnMut() -> [f32; 2],
        component: Component,
        material: &'static str,
    ) -> bool {
        if !self.is_active(context, component) {
            return false;
        }
        match component {
            Component::ChromaticAberration => self.chromatic_aberration.prepare(context, material),
            Component::ColorGrading => self.color_grading.prepare(context, material),
            Component::Vignette => vignette::prepare(context, material),
            Component::UserLut => user_lut::prepare(context, material),
            Component::Grain => self.grain.prepare(context, material, noise()),
            Component::Dithering => self.dithering.prepare(context, material, noise()),
            _ => {}
        }
        true
    }
}

fn camera_flags(context: &PostProcessingContext, component: Component) -> i32 {
    match component {
        Component::DebugViews => debug_views::get_camera_flags(context),
        Component::AmbientOcclusion => AmbientOcclusionComponent::get_camera_flags(context),
        Component::ScreenSpaceReflection => screen_space_reflection::CAMERA_FLAGS,
        Component::Fog | Component::DepthOfField => DEPTH,
        Component::MotionBlur | Component::Taa => DEPTH | MOTION_VECTORS,
        _ => 0,
    }
}

fn camera_event(context: &PostProcessingContext, component: Component) -> CameraEvent {
    match component {
        Component::DebugViews => debug_views::get_camera_event(context),
        Component::AmbientOcclusion => AmbientOcclusionComponent::get_camera_event(context),
        Component::ScreenSpaceReflection => CameraEvent::AfterFinalPass,
        Component::Fog => CameraEvent::AfterImageEffectsOpaque,
        _ => CameraEvent::BeforeImageEffects,
    }
}

fn name_of(component: Component) -> &'static str {
    match component {
        Component::DebugViews => "Builtin Debug Views",
        Component::AmbientOcclusion => "Ambient Occlusion",
        Component::ScreenSpaceReflection => "Screen Space Reflection",
        Component::Fog => "Fog",
        _ => "Motion Blur",
    }
}

impl PostProcessingBehaviour {
    fn context<'a>(
        &'a mut self,
        drawing: &'a mut Drawing,
        profile: &'a mut PostProcessingProfile,
        time: Time,
    ) -> (&'a mut Effects, PostProcessingContext<'a>) {
        let context = PostProcessingContext {
            drawing,
            profile,
            material_factory: &mut self.material_factory,
            render_texture_factory: &mut self.render_texture_factory,
            interrupted: &mut self.interrupted,
            time,
        };
        (&mut self.effects, context)
    }

    pub fn on_enable(&mut self) {
        *self = Self {
            has_a_camera: self.has_a_camera,
            previous_profile: self.previous_profile,
            jittered_matrix: self.jittered_matrix,
            ..Self::default()
        };
    }

    pub fn on_pre_cull(&mut self, drawing: &mut Drawing, profile: Option<&mut PostProcessingProfile>, time: Time) {
        self.has_a_camera = true;
        let Some(profile) = profile else { return };
        self.interrupted = false;
        if self.previous_profile.replace(profile.instance) != Some(profile.instance) {
            self.disable_components(drawing, profile, time);
        }
        self.check_observers(drawing, profile, time);
        let jittered = self.jittered_matrix;
        let (effects, mut context) = self.context(drawing, profile, time);
        let active = COMPONENTS.into_iter().filter(|component| effects.is_active(&context, *component));
        let flags = active.fold(0, |flags, component| flags | camera_flags(&context, component));
        context.drawing.say(Call::KeepsDepth(flags));
        if TaaComponent::is_active(&context) && !context.profile.debug_views.will_interrupt() {
            effects.taa.set_projection_matrix(&mut context, jittered);
        }
    }

    pub fn on_pre_render(
        &mut self,
        drawing: &mut Drawing,
        profile: Option<&mut PostProcessingProfile>,
        utils: &mut GraphicsUtils,
        time: Time,
    ) {
        let Some(profile) = profile else { return };
        for component in WITH_COMMANDS.into_iter().chain([Component::MotionBlur]) {
            self.try_execute_command_buffer((drawing, profile), utils, time, component);
        }
    }

    pub fn on_post_render(&mut self, drawing: &mut Drawing, profile: Option<&mut PostProcessingProfile>, time: Time) {
        let Some(profile) = profile else { return };
        let (_, context) = self.context(drawing, profile, time);
        if TaaComponent::is_active(&context) && !context.profile.debug_views.will_interrupt() {
            context.drawing.say(Call::SeesAsBefore);
        }
    }

    pub fn on_render_image(
        &mut self,
        (drawing, profile): (&mut Drawing, Option<&mut PostProcessingProfile>),
        utils: &mut GraphicsUtils,
        time: Time,
        (source, destination): (Texture, Option<Texture>),
        mut noise: impl FnMut() -> [f32; 2],
    ) {
        let Some(profile) = profile else { return drawing.copy(Some(source), destination) };
        let (effects, mut own) = self.context(drawing, profile, time);
        let context = &mut own;
        let is_fxaa_active = fxaa::is_active(context);
        let is_taa_active = TaaComponent::is_active(context);
        let is_depth_of_field_active = depth_of_field::is_active(context);
        let uber = context.material(UBER_SHADER);
        context.drawing.say(Call::ForgetsKeywords(uber));
        let mut picture = source;
        if is_taa_active {
            let smoothed = context.render_texture_factory.get_like(context.drawing, picture);
            effects.taa.render(context, picture, smoothed);
            picture = smoothed;
        }
        let mut exposure = utils.white_texture(context.drawing);
        let mut has_changed = eye_adaptation::is_active(context);
        if has_changed {
            exposure = effects.eye_adaptation.prepare(context, picture);
        }
        context.drawing.set(uber, "_AutoExposure", Value::Texture(Some(exposure)));
        if is_depth_of_field_active {
            has_changed = true;
            let blending = context.profile.antialiasing.settings.taa.motion_blending;
            let smoothing = is_taa_active.then_some(Smoothing { jitter: effects.taa.jitter_vector, blending });
            effects.depth_of_field.prepare(context, picture, uber, smoothing);
        }
        if bloom::is_active(context) {
            has_changed = true;
            bloom::prepare(context, picture, uber, Some(exposure));
        }
        let on_the_whole =
            [Component::ChromaticAberration, Component::ColorGrading, Component::Vignette, Component::UserLut];
        for component in on_the_whole {
            has_changed |= effects.try_prepare(context, &mut noise, component, uber);
        }
        let at_the_end = [Component::Grain, Component::Dithering];
        if is_fxaa_active {
            let material = context.material(fxaa::SHADER);
            context.drawing.say(Call::ForgetsKeywords(material));
            for component in at_the_end {
                effects.try_prepare(context, &mut noise, component, material);
            }
            if has_changed {
                let graded = context.render_texture_factory.get_like(context.drawing, picture);
                context.drawing.blit(Some(picture), Some(graded), uber, 0);
                picture = graded;
            }
            fxaa::render(context, picture, destination);
        } else {
            for component in at_the_end {
                has_changed |= effects.try_prepare(context, &mut noise, component, uber);
            }
            if has_changed {
                if !context.drawing.card.is_linear {
                    context.drawing.say(Call::Enables(uber, "UNITY_COLORSPACE_GAMMA"));
                }
                context.drawing.blit(Some(picture), destination, uber, 0);
            } else {
                context.drawing.copy(Some(picture), destination);
            }
        }
        context.render_texture_factory.release_all(context.drawing);
    }

    pub fn on_gui(&mut self, drawing: &mut Drawing, profile: Option<&mut PostProcessingProfile>, is_repaint: bool) {
        let time = Time::default();
        let Some(profile) = profile.filter(|_| self.has_a_camera && is_repaint) else { return };
        let (effects, mut context) = self.context(drawing, profile, time);
        let shows = |context: &PostProcessingContext, mode| context.profile.debug_views.is_mode_active(mode);
        if eye_adaptation::is_active(&context) && shows(&context, Mode::EyeAdaptation) {
            effects.eye_adaptation.on_gui(&mut context);
        } else if color_grading::is_active(&context) && shows(&context, Mode::LogLut) {
            color_grading::on_gui(&mut context);
        } else if user_lut::is_active(&context) && shows(&context, Mode::UserLut) {
            user_lut::on_gui(&mut context);
        }
    }

    pub fn on_disable(
        &mut self,
        drawing: &mut Drawing,
        profile_of_the_components: Option<&mut PostProcessingProfile>,
        utils: &mut GraphicsUtils,
        time: Time,
    ) {
        for (_, event) in self.command_buffers.take_all() {
            drawing.say(Call::TakesDown(event));
            drawing.later(Later::IsGone);
        }
        if let Some(profile) = profile_of_the_components {
            self.disable_components(drawing, profile, time);
        }
        if self.has_a_camera {
            drawing.say(Call::KeepsDepth(0));
        }
        self.material_factory.dispose();
        self.render_texture_factory.dispose(drawing);
        utils.dispose();
    }

    pub fn start_noise_again(&mut self) {
        self.effects.dithering.start_again();
    }

    pub fn count_a_picture(&mut self) {
        self.effects.dithering.count_a_picture();
    }

    pub fn reset_temporal_effects(&mut self, drawing: &mut Drawing) {
        self.effects.taa.reset_history();
        self.effects.motion_blur.reset_history(drawing);
        self.effects.eye_adaptation.reset_history();
    }

    fn check_observers(&mut self, drawing: &mut Drawing, profile: &mut PostProcessingProfile, time: Time) {
        let now = COMPONENTS.map(|component| is_enabled(profile, component));
        let before = std::mem::replace(&mut self.states, now);
        let changed = |to: bool| {
            let changes = COMPONENTS.into_iter().zip(before).zip(now);
            changes.filter(move |((_, before), now)| before != now && *now == to).map(|((own, _), _)| own)
        };
        let (effects, mut context) = self.context(drawing, profile, time);
        changed(false).for_each(|component| effects.on_disable(&mut context, component));
        changed(true).for_each(|component| effects.on_enable(component));
    }

    fn disable_components(&mut self, drawing: &mut Drawing, profile: &mut PostProcessingProfile, time: Time) {
        let (effects, mut context) = self.context(drawing, profile, time);
        for component in COMPONENTS {
            if is_enabled(context.profile, component) {
                effects.on_disable(&mut context, component);
            }
        }
    }

    fn add_command_buffer(&mut self, drawing: &mut Drawing, component: Component, event: CameraEvent) {
        drawing.later(Later::IsNamed(name_of(component)));
        drawing.say(Call::HangsUp(event));
        self.command_buffers.insert((component, event));
    }

    fn remove_command_buffer(&mut self, drawing: &mut Drawing, component: Component) {
        if let Some((_, event)) = self.command_buffers.remove(|(own, _)| *own == component) {
            drawing.say(Call::TakesDown(event));
            drawing.later(Later::IsGone);
        }
    }

    fn get_command_buffer(&mut self, drawing: &mut Drawing, component: Component, event: CameraEvent) {
        if self.command_buffers.find(|own| *own == (component, event)).is_some() {
            return;
        }
        self.remove_command_buffer(drawing, component);
        self.add_command_buffer(drawing, component, event);
    }

    fn try_execute_command_buffer(
        &mut self,
        (drawing, profile): (&mut Drawing, &mut PostProcessingProfile),
        utils: &mut GraphicsUtils,
        time: Time,
        component: Component,
    ) {
        let (effects, context) = self.context(drawing, profile, time);
        if !effects.is_active(&context, component) {
            return self.remove_command_buffer(drawing, component);
        }
        let event = camera_event(&context, component);
        self.get_command_buffer(drawing, component, event);
        drawing.later(Later::Clears);
        let (effects, mut context) = self.context(drawing, profile, time);
        effects.populate(&mut context, utils, component);
    }
}

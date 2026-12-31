use super::builtin_debug_views_model::Mode;
use super::drawing::{Call, CameraEvent, Filter, Format, Later, Place, ReadWrite, Room, Shape};
use super::post_processing_context::PostProcessingContext;
use super::{DEPTH, DEPTH_NORMALS, MOTION_VECTORS};

const SHADER: &str = "Builtin_Debug_Views";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pass {
    Depth,
    Normals,
    MovecOpacity,
    MovecImaging,
    MovecArrows,
}

#[derive(Clone, Copy, Debug, Default)]
struct ArrowArray {
    column_count: i32,
    row_count: i32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct BuiltinDebugViewsComponent {
    arrows: Option<ArrowArray>,
}

impl ArrowArray {
    fn build_mesh(&mut self, context: &mut PostProcessingContext, columns: i32, rows: i32) {
        const ARROW: [[f32; 3]; 6] =
            [[0.0; 3], [0.0, 1.0, 0.0], [0.0, 1.0, 0.0], [-1.0, 1.0, 0.0], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0]];
        let middle = |index: i32, count: i32| (0.5 + index as f32) / count as f32;
        let cells = || (0..rows).flat_map(|row| (0..columns).map(move |column| [column, row]));
        let points: Vec<[f32; 3]> = cells().flat_map(|_| ARROW).collect();
        let places = cells().flat_map(|[column, row]| [[middle(column, columns), middle(row, rows)]; ARROW.len()]);
        let lines = Shape::Lines((0..points.len() as i32).collect());
        let shape = [Shape::Made, Shape::Points(points), Shape::Places(places.collect()), lines, Shape::Uploaded];
        context.drawing.calls.extend(shape.map(Call::Shape));
        (self.column_count, self.row_count) = (columns, rows);
    }
}

pub fn is_active(context: &PostProcessingContext) -> bool {
    matches!(context.profile.debug_views.settings.mode, Mode::Depth | Mode::Normals | Mode::MotionVectors)
}

pub fn get_camera_flags(context: &PostProcessingContext) -> i32 {
    match context.profile.debug_views.settings.mode {
        Mode::Normals => DEPTH_NORMALS,
        Mode::MotionVectors => DEPTH | MOTION_VECTORS,
        Mode::Depth => DEPTH,
        _ => 0,
    }
}

pub fn get_camera_event(context: &PostProcessingContext) -> CameraEvent {
    if context.profile.debug_views.is_mode_active(Mode::MotionVectors) {
        CameraEvent::BeforeImageEffects
    } else {
        CameraEvent::BeforeImageEffectsOpaque
    }
}

fn depth_pass(context: &mut PostProcessingContext) {
    let material = context.material(SHADER);
    let scale = context.profile.debug_views.settings.depth_scale;
    context.drawing.later(Later::SetsFloat("_DepthScale", 1.0 / scale));
    context.drawing.later(Later::Draws {
        from: Place::Nothing,
        to: Place::CameraTarget,
        material: Some(material),
        pass: Pass::Depth as i32,
    });
}

fn depth_normals_pass(context: &mut PostProcessingContext) {
    let material = context.material(SHADER);
    context.drawing.later(Later::Draws {
        from: Place::Nothing,
        to: Place::CameraTarget,
        material: Some(material),
        pass: Pass::Normals as i32,
    });
}

impl BuiltinDebugViewsComponent {
    pub fn populate_command_buffer(&mut self, context: &mut PostProcessingContext) {
        let material = context.material(SHADER);
        context.drawing.say(Call::ForgetsKeywords(material));
        if context.is_g_buffer_available() {
            context.drawing.say(Call::Enables(material, "SOURCE_GBUFFER"));
        }
        match context.profile.debug_views.settings.mode {
            Mode::Depth => depth_pass(context),
            Mode::Normals => depth_normals_pass(context),
            Mode::MotionVectors => self.motion_vectors_pass(context),
            _ => {}
        }
        context.interrupt();
    }

    fn motion_vectors_pass(&mut self, context: &mut PostProcessingContext) {
        let material = context.material(SHADER);
        let settings = context.profile.debug_views.settings;
        let size = context.size();
        let room = |name| Room {
            name,
            size,
            depth: 0,
            filter: Filter::Bilinear,
            format: Format::Default,
            kind: ReadWrite::Default,
        };
        let draws = |from, to, pass: Pass| Later::Draws { from, to, material: Some(material), pass: pass as i32 };
        let mut picture = "_TempRT";
        let steps = [
            Later::Takes(room(picture)),
            Later::SetsFloat("_Opacity", settings.source_opacity),
            Later::SetsTexture("_MainTex", Place::CameraTarget),
            draws(Place::CameraTarget, Place::Named(picture), Pass::MovecOpacity),
        ];
        context.drawing.calls.extend(steps.map(Call::Later));
        if settings.motion_image_opacity > 0.0 && settings.motion_image_amplitude > 0.0 {
            let next = "_TempRT2";
            let steps = [
                Later::Takes(room(next)),
                Later::SetsFloat("_Opacity", settings.motion_image_opacity),
                Later::SetsFloat("_Amplitude", settings.motion_image_amplitude),
                Later::SetsTexture("_MainTex", Place::Named(picture)),
                draws(Place::Named(picture), Place::Named(next), Pass::MovecImaging),
                Later::GivesBack(picture),
            ];
            context.drawing.calls.extend(steps.map(Call::Later));
            picture = next;
        }
        if settings.motion_vectors_opacity > 0.0 && settings.motion_vectors_amplitude > 0.0 {
            self.prepare_arrows(context);
            let height = 1.0 / settings.motion_vectors_resolution as f32;
            let width = f64::from(height) * f64::from(size[1] as f32) / f64::from(size[0] as f32);
            let steps = [
                Later::SetsVector("_Scale", [width as f32, height, 0.0, 0.0]),
                Later::SetsFloat("_Opacity", settings.motion_vectors_opacity),
                Later::SetsFloat("_Amplitude", settings.motion_vectors_amplitude),
                Later::DrawsAShape { material, pass: Pass::MovecArrows as i32 },
            ];
            context.drawing.calls.extend(steps.map(Call::Later));
        }
        let steps = [
            Later::SetsTexture("_MainTex", Place::Named(picture)),
            Later::Draws { from: Place::Named(picture), to: Place::CameraTarget, material: None, pass: -1 },
            Later::GivesBack(picture),
        ];
        context.drawing.calls.extend(steps.map(Call::Later));
    }

    fn prepare_arrows(&mut self, context: &mut PostProcessingContext) {
        let rows = context.profile.debug_views.settings.motion_vectors_resolution;
        let columns = rows * context.drawing.screen[0] / context.drawing.screen[1];
        let arrows = self.arrows.get_or_insert_default();
        if (arrows.column_count, arrows.row_count) != (columns, rows) {
            arrows.build_mesh(context, columns, rows);
        }
    }

    pub fn on_disable(&mut self) {
        self.arrows = None;
    }
}

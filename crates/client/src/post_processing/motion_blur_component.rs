use super::drawing::{Call, Drawing, Filter, Format, Later, Place, ReadWrite, Room, Texture};
use super::graphics_utils::GraphicsUtils;
use super::post_processing_context::{PostProcessingContext, Time};
use super::{BLIT, approximately};

const SHADER: &str = "Motion_Blur";
const LUMA_TEXTURES: [&str; 4] = ["_History1LumaTex", "_History2LumaTex", "_History3LumaTex", "_History4LumaTex"];
const CHROMA_TEXTURES: [&str; 4] =
    ["_History1ChromaTex", "_History2ChromaTex", "_History3ChromaTex", "_History4ChromaTex"];
const WEIGHTS: [&str; 4] = ["_History1Weight", "_History2Weight", "_History3Weight", "_History4Weight"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Pass {
    VelocitySetup,
    TileMax1,
    TileMax2,
    TileMaxV,
    NeighborMax,
    Reconstruction,
    FrameCompression,
    FrameBlendingChroma,
    FrameBlendingRaw,
}

#[derive(Clone, Copy, Debug)]
struct ReconstructionFilter {
    packed_format: Format,
}

#[derive(Clone, Copy, Debug, Default)]
struct Frame {
    luma: Option<Texture>,
    chroma: Option<Texture>,
    time: f32,
}

#[derive(Clone, Copy, Debug)]
struct FrameBlendingFilter {
    uses_compression: bool,
    raw_format: Format,
    frames: [Frame; 4],
    last_frame_count: i32,
}

#[derive(Clone, Copy, Debug)]
pub struct MotionBlurComponent {
    reconstruction_filter: Option<ReconstructionFilter>,
    frame_blending_filter: Option<FrameBlendingFilter>,
    is_first_frame: bool,
}

impl Default for MotionBlurComponent {
    fn default() -> Self {
        Self { reconstruction_filter: None, frame_blending_filter: None, is_first_frame: true }
    }
}

fn room(name: &'static str, size: [i32; 2], format: Format, kind: ReadWrite) -> Later {
    Later::Takes(Room { name, size, depth: 0, filter: Filter::Point, format, kind })
}

impl ReconstructionFilter {
    fn new(drawing: &Drawing) -> Self {
        let knows_it = drawing.card.formats.contains(&Format::Argb2101010);
        Self { packed_format: if knows_it { Format::Argb2101010 } else { Format::Argb32 } }
    }

    fn process_image(
        self,
        context: &mut PostProcessingContext,
        source: Place,
        destination: Place,
        material: &'static str,
    ) {
        let settings = context.profile.motion_blur.settings;
        let size = context.size();
        let radius = (5.0 * f64::from(size[1] as f32) / 100.0) as i32;
        let tile = ((radius - 1) / 8 + 1) * 8;
        let part = |count: i32| size.map(|side| side / count);
        let vectors = |name, size| room(name, size, Format::RgHalf, ReadWrite::Linear);
        let main = |name| Later::SetsTexture("_MainTex", Place::Named(name));
        let draws = |from, to, pass: Pass| Later::Draws { from, to, material: Some(material), pass: pass as i32 };
        let between = |from, to, pass| draws(Place::Named(from), Place::Named(to), pass);
        let tiles = tile as f32 / 8.0;
        let offset = (f64::from(tiles) - 1.0) as f32 * -0.5;
        let steps = [
            Later::SetsFloat("_VelocityScale", settings.shutter_angle / 360.0),
            Later::SetsFloat("_MaxBlurRadius", radius as f32),
            Later::SetsFloat("_RcpMaxBlurRadius", 1.0 / radius as f32),
            room("_VelocityTex", size, self.packed_format, ReadWrite::Linear),
            draws(Place::Nothing, Place::Named("_VelocityTex"), Pass::VelocitySetup),
            vectors("_Tile2RT", part(2)),
            main("_VelocityTex"),
            between("_VelocityTex", "_Tile2RT", Pass::TileMax1),
            vectors("_Tile4RT", part(4)),
            main("_Tile2RT"),
            between("_Tile2RT", "_Tile4RT", Pass::TileMax2),
            Later::GivesBack("_Tile2RT"),
            vectors("_Tile8RT", part(8)),
            main("_Tile4RT"),
            between("_Tile4RT", "_Tile8RT", Pass::TileMax2),
            Later::GivesBack("_Tile4RT"),
            Later::SetsVector("_TileMaxOffs", [offset, offset, 0.0, 0.0]),
            Later::SetsFloat("_TileMaxLoop", tiles.trunc()),
            vectors("_TileVRT", part(tile)),
            main("_Tile8RT"),
            between("_Tile8RT", "_TileVRT", Pass::TileMaxV),
            Later::GivesBack("_Tile8RT"),
            vectors("_NeighborMaxTex", part(tile)),
            main("_TileVRT"),
            between("_TileVRT", "_NeighborMaxTex", Pass::NeighborMax),
            Later::GivesBack("_TileVRT"),
            Later::SetsFloat("_LoopCount", (settings.sample_count / 2).clamp(1, 64) as f32),
            Later::SetsTexture("_MainTex", source),
            draws(source, destination, Pass::Reconstruction),
            Later::GivesBack("_VelocityTex"),
            Later::GivesBack("_NeighborMaxTex"),
        ];
        context.drawing.calls.extend(steps.map(Call::Later));
    }
}

impl Frame {
    fn calculate_weight(&self, strength: f32, current_time: f32) -> f32 {
        const LONG_AGO: f32 = 80.0;
        const JUST_NOW: f32 = 16.0;
        if approximately(self.time, 0.0) {
            return 0.0;
        }
        let share = f64::from(strength.clamp(0.0, 1.0));
        let fades = (f64::from(LONG_AGO) + f64::from(JUST_NOW - LONG_AGO) * share) as f32;
        let power = ((f64::from(self.time) - f64::from(current_time)) * f64::from(fades)) as f32;
        f64::from(power).exp() as f32
    }

    fn release(&mut self, drawing: &mut Drawing) {
        for texture in [self.luma.take(), self.chroma.take()].into_iter().flatten() {
            drawing.release_temporary(texture);
        }
    }

    fn make_record(
        &mut self,
        context: &mut PostProcessingContext,
        utils: &mut GraphicsUtils,
        source: Place,
        material: &'static str,
    ) {
        let size = context.size();
        let drawing = &mut *context.drawing;
        self.release(drawing);
        let [luma, chroma] = [(); 2].map(|()| drawing.get_temporary(size, 0, Format::R8, ReadWrite::Linear));
        (self.luma, self.chroma) = (Some(luma), Some(chroma));
        drawing.set_filter(luma, Filter::Point);
        drawing.set_filter(chroma, Filter::Point);
        drawing.later(Later::SetsTexture("_MainTex", source));
        drawing.later(Later::AimsAt([Place::Texture(luma), Place::Texture(chroma)], Place::Texture(luma)));
        utils.make_the_quad(drawing);
        drawing.later(Later::DrawsAShape { material, pass: Pass::FrameCompression as i32 });
        self.time = context.time.time;
    }

    fn make_record_raw(&mut self, context: &mut PostProcessingContext, source: Place, format: Format) {
        let size = context.size();
        let drawing = &mut *context.drawing;
        self.release(drawing);
        let luma = drawing.get_temporary(size, 0, format, ReadWrite::Default);
        self.luma = Some(luma);
        drawing.set_filter(luma, Filter::Point);
        drawing.later(Later::SetsTexture("_MainTex", source));
        drawing.later(Later::Draws { from: source, to: Place::Texture(luma), material: None, pass: -1 });
        self.time = context.time.time;
    }
}

fn preferred_format(drawing: &Drawing) -> Format {
    let small = [Format::Rgb565, Format::Argb1555, Format::Argb4444];
    small.into_iter().find(|format| drawing.card.formats.contains(format)).unwrap_or(Format::Default)
}

impl FrameBlendingFilter {
    fn new(drawing: &Drawing) -> Self {
        let uses_compression = drawing.card.formats.contains(&Format::R8) && drawing.card.render_targets > 1;
        let raw_format = preferred_format(drawing);
        Self { uses_compression, raw_format, frames: [Frame::default(); 4], last_frame_count: 0 }
    }

    /// The game gives back copies of its frames, so each still knows its textures afterwards.
    fn dispose(self, drawing: &mut Drawing) {
        self.frames.into_iter().for_each(|mut frame| frame.release(drawing));
    }

    fn push_frame(
        &mut self,
        context: &mut PostProcessingContext,
        utils: &mut GraphicsUtils,
        source: Place,
        material: &'static str,
    ) {
        let frame_count = context.time.frame_count;
        if frame_count == self.last_frame_count {
            return;
        }
        let frame = &mut self.frames[frame_count as usize % 4];
        if self.uses_compression {
            frame.make_record(context, utils, source, material);
        } else {
            frame.make_record_raw(context, source, self.raw_format);
        }
        self.last_frame_count = frame_count;
    }

    fn blend_frames(
        &self,
        drawing: &mut Drawing,
        (strength, time): (f32, Time),
        (source, destination): (Place, Place),
        material: &'static str,
    ) {
        let frames = [1, 2, 3, 4].map(|ago| self.frames[(time.frame_count + 4 - ago) as usize % 4]);
        for (name, frame) in LUMA_TEXTURES.into_iter().zip(&frames) {
            drawing.later(Later::SetsTexture(name, frame.luma.into()));
        }
        for (name, frame) in CHROMA_TEXTURES.into_iter().zip(&frames) {
            drawing.later(Later::SetsTexture(name, frame.chroma.into()));
        }
        for (name, frame) in WEIGHTS.into_iter().zip(&frames) {
            drawing.later(Later::SetsFloat(name, frame.calculate_weight(strength, time.time)));
        }
        let pass = if self.uses_compression { Pass::FrameBlendingChroma } else { Pass::FrameBlendingRaw };
        drawing.later(Later::SetsTexture("_MainTex", source));
        drawing.later(Later::Draws { from: source, to: destination, material: Some(material), pass: pass as i32 });
    }
}

impl MotionBlurComponent {
    fn reconstruction_filter(&mut self, drawing: &Drawing) -> ReconstructionFilter {
        *self.reconstruction_filter.get_or_insert_with(|| ReconstructionFilter::new(drawing))
    }

    fn frame_blending_filter(&mut self, drawing: &Drawing) -> &mut FrameBlendingFilter {
        self.frame_blending_filter.get_or_insert_with(|| FrameBlendingFilter::new(drawing))
    }

    pub fn is_active(&mut self, context: &PostProcessingContext) -> bool {
        let model = &context.profile.motion_blur;
        let card = &context.drawing.card;
        let mut has_vectors = || {
            self.reconstruction_filter(context.drawing);
            card.supports_motion_vectors
        };
        let is_seen = model.enabled
            && (model.settings.shutter_angle > 0.0 && has_vectors() || model.settings.frame_blending > 0.0);
        is_seen && !card.is_open_gl_es_2 && !*context.interrupted
    }

    pub fn reset_history(&mut self, drawing: &mut Drawing) {
        if let Some(filter) = self.frame_blending_filter.take() {
            filter.dispose(drawing);
        }
    }

    pub fn on_enable(&mut self) {
        self.is_first_frame = true;
    }

    pub fn populate_command_buffer(&mut self, context: &mut PostProcessingContext, utils: &mut GraphicsUtils) {
        if std::mem::take(&mut self.is_first_frame) {
            return;
        }
        let material = context.material(SHADER);
        let blit = context.material(BLIT);
        let settings = context.profile.motion_blur.settings;
        let (camera, temporary) = (Place::CameraTarget, Place::Named("_TempRT"));
        context.drawing.later(room("_TempRT", context.size(), context.default_format(), ReadWrite::Default));
        let (moves, blends) = (settings.shutter_angle > 0.0, settings.frame_blending > 0.0);
        if moves && blends {
            self.reconstruction_filter(context.drawing).process_image(context, camera, temporary, material);
        } else if moves || blends {
            context.drawing.later(Later::SetsTexture("_MainTex", camera));
            context.drawing.later(Later::Draws { from: camera, to: temporary, material: Some(blit), pass: 0 });
        }
        if blends {
            let how = (settings.frame_blending, context.time);
            let filter = self.frame_blending_filter(context.drawing);
            filter.blend_frames(context.drawing, how, (temporary, camera), material);
            filter.push_frame(context, utils, temporary, material);
        } else if moves {
            self.reconstruction_filter(context.drawing).process_image(context, temporary, camera, material);
        }
        context.drawing.later(Later::GivesBack("_TempRT"));
    }

    pub fn on_disable(&mut self, drawing: &mut Drawing) {
        if let Some(filter) = self.frame_blending_filter {
            filter.dispose(drawing);
        }
    }
}

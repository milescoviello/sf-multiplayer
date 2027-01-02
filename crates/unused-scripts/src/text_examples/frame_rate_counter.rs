use sf_physics::math::{Quat, Vec3, vec3};

use super::engine::Engine;
use super::label::{Alignment, Label};

pub(super) const SANS: &str = "Fonts & Materials/LiberationSans SDF";
pub(super) const SANS_OVERLAY: &str = "Fonts & Materials/LiberationSans SDF - Overlay";

/// `TMP_FrameRateCounter`, `TMP_UiFrameRateCounter` and `TMPro_InstructionOverlay` each have a copy of their own in the game.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FpsCounterAnchorPositions {
    TopLeft,
    BottomLeft,
    TopRight,
    BottomRight,
}

impl FpsCounterAnchorPositions {
    pub(super) fn alignment(self) -> Alignment {
        match self {
            Self::TopLeft => Alignment::TopLeft,
            Self::BottomLeft => Alignment::BottomLeft,
            Self::TopRight => Alignment::TopRight,
            Self::BottomRight => Alignment::BottomRight,
        }
    }

    pub(super) fn corner(self) -> [f32; 2] {
        match self {
            Self::TopLeft => [0.0, 1.0],
            Self::BottomLeft => [0.0, 0.0],
            Self::TopRight => [1.0, 1.0],
            Self::BottomRight => [1.0, 0.0],
        }
    }

    pub(super) fn in_the_view(self) -> Vec3 {
        let [x, y] = self.corner();
        vec3(x, y, 100.0)
    }
}

pub trait Camera {
    fn viewport_to_world_point(&self, point: Vec3) -> Vec3;
}

#[derive(Clone, Debug)]
pub(super) struct Frames {
    pub update_interval: f32,
    last_interval: f32,
    counted: i32,
}

impl Default for Frames {
    fn default() -> Self {
        Self { update_interval: 5.0, last_interval: 0.0, counted: 0 }
    }
}

impl Frames {
    pub fn start(&mut self, real_time: f32) {
        self.last_interval = real_time;
        self.counted = 0;
    }

    pub fn count(&mut self, label: &mut Label, real_time: f32) {
        const SLOWEST: f32 = 1e-5;
        self.counted += 1;
        if f64::from(real_time) > f64::from(self.last_interval) + f64::from(self.update_interval) {
            let per_second =
                (f64::from(self.counted as f32) / (f64::from(real_time) - f64::from(self.last_interval))) as f32;
            let milliseconds = 1000.0 / if per_second > SLOWEST { per_second } else { SLOWEST };
            let color = if per_second < 30.0 {
                "<color=yellow>"
            } else if per_second < 10.0 {
                "<color=red>"
            } else {
                "<color=green>"
            };
            let text = format!("{color}{{0:2}}</color> FPS \n{{1:2}} <#8080ff>MS");
            label.set_text_with(&text, [per_second, milliseconds, 0.0]);
            self.start(real_time);
        }
    }
}

pub(super) fn dress(label: &mut Label, engine: &impl Engine) {
    if let Some(font) = engine.font(SANS) {
        label.set_font(font);
    }
    label.font_shared_material = engine.material(SANS_OVERLAY);
    label.is_overlay = true;
}

#[derive(Clone, Debug)]
pub struct FrameRateCounter {
    pub anchor_position: FpsCounterAnchorPositions,
    pub label: Label,
    pub position: Vec3,
    pub local_rotation: Quat,
    frames: Frames,
    last_anchor_position: FpsCounterAnchorPositions,
}

impl FrameRateCounter {
    pub const TARGET_FRAME_RATE: i32 = -1;

    pub fn awake(
        anchor_position: FpsCounterAnchorPositions,
        update_interval: f32,
        camera: &impl Camera,
        engine: &impl Engine,
    ) -> Self {
        let mut label = Label { enable_word_wrapping: false, font_size: 24.0, ..engine.new_label() };
        dress(&mut label, engine);
        let mut own = Self {
            anchor_position,
            label,
            position: Vec3::ZERO,
            local_rotation: Quat::IDENTITY,
            frames: Frames { update_interval, ..Frames::default() },
            last_anchor_position: anchor_position,
        };
        own.set_frame_counter_position(anchor_position, camera);
        own
    }

    pub fn start(&mut self, real_time: f32) {
        self.frames.start(real_time);
    }

    pub fn update(&mut self, camera: &impl Camera, real_time: f32) {
        if self.anchor_position != self.last_anchor_position {
            self.set_frame_counter_position(self.anchor_position, camera);
        }
        self.last_anchor_position = self.anchor_position;
        self.frames.count(&mut self.label, real_time);
    }

    fn set_frame_counter_position(&mut self, anchor: FpsCounterAnchorPositions, camera: &impl Camera) {
        self.label.margin = [1.0; 4];
        self.label.alignment = anchor.alignment();
        self.label.pivot = anchor.corner();
        self.position = camera.viewport_to_world_point(anchor.in_the_view());
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Frame {
    pub pivot: [f32; 2],
    pub anchor_min: [f32; 2],
    pub anchor_max: [f32; 2],
    pub anchored_position: [f32; 2],
}

#[derive(Clone, Debug)]
pub struct UiFrameRateCounter {
    pub anchor_position: FpsCounterAnchorPositions,
    pub label: Label,
    pub frame: Frame,
    frames: Frames,
    last_anchor_position: FpsCounterAnchorPositions,
}

impl UiFrameRateCounter {
    pub const TARGET_FRAME_RATE: i32 = 120;

    pub fn awake(anchor_position: FpsCounterAnchorPositions, update_interval: f32, engine: &impl Engine) -> Self {
        let mut label = Label { enable_word_wrapping: false, font_size: 36.0, ..engine.new_label() };
        dress(&mut label, engine);
        let mut own = Self {
            anchor_position,
            label,
            frame: Frame::default(),
            frames: Frames { update_interval, ..Frames::default() },
            last_anchor_position: anchor_position,
        };
        own.set_frame_counter_position(anchor_position);
        own
    }

    pub fn start(&mut self, real_time: f32) {
        self.frames.start(real_time);
    }

    pub fn update(&mut self, real_time: f32) {
        if self.anchor_position != self.last_anchor_position {
            self.set_frame_counter_position(self.anchor_position);
        }
        self.last_anchor_position = self.anchor_position;
        self.frames.count(&mut self.label, real_time);
    }

    fn set_frame_counter_position(&mut self, anchor: FpsCounterAnchorPositions) {
        self.label.alignment = anchor.alignment();
        let corner = anchor.corner();
        let near = corner.map(|side| if side > 0.0 { 0.99 } else { 0.01 });
        self.frame = Frame { pivot: corner, anchor_min: near, anchor_max: near, anchored_position: corner };
    }
}

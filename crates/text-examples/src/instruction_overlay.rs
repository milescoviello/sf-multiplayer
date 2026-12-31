use sf_physics::math::{Quat, Vec3};

use crate::engine::Engine;
use crate::frame_rate_counter::{Camera, FpsCounterAnchorPositions, dress};
use crate::label::Label;

const INSTRUCTIONS: &str = "Camera Control - <#ffff00>Shift + RMB\n</color>Zoom - <#ffff00>Mouse wheel.";

#[derive(Clone, Debug)]
pub struct InstructionOverlay {
    pub anchor_position: FpsCounterAnchorPositions,
    pub label: Label,
    pub container_anchor: FpsCounterAnchorPositions,
    pub position: Vec3,
    pub local_rotation: Quat,
}

impl InstructionOverlay {
    pub fn awake(anchor_position: FpsCounterAnchorPositions, camera: &impl Camera, engine: &impl Engine) -> Self {
        let mut label = Label { font_size: 30.0, ..engine.new_label() };
        dress(&mut label, engine);
        label.set_text(INSTRUCTIONS);
        let mut own = Self {
            anchor_position,
            label,
            container_anchor: anchor_position,
            position: Vec3::ZERO,
            local_rotation: Quat::IDENTITY,
        };
        own.set_frame_counter_position(anchor_position, camera);
        own
    }

    fn set_frame_counter_position(&mut self, anchor: FpsCounterAnchorPositions, camera: &impl Camera) {
        self.container_anchor = anchor;
        self.position = camera.viewport_to_world_point(anchor.in_the_view());
    }
}

use sf_maps::{Drive, Give, Joint, Motion, Part};
use sf_physics::{BodyId, JointId};
use sf_stage::{Level, Stage};

use crate::fighter::Brawl;

const HOLDS_UP_TO: f32 = 8000.0;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Glue {
    node: usize,
    joint: Option<(JointId, BodyId)>,
}

fn firm() -> Joint {
    const PROJECTED_FROM: f32 = 0.1;
    let still = Drive { spring: 0.0, damper: 0.0, max_force: f32::MAX };
    Joint {
        file_order: 0,
        connected: None,
        anchor: [0.0; 3],
        connected_anchor: [0.0; 3],
        finds_connected_anchor: true,
        axis: [1.0, 0.0, 0.0],
        secondary_axis: [0.0, 1.0, 0.0],
        linear: [Motion::Locked; 3],
        angular: [Motion::Locked; 3],
        linear_limit: 0.0,
        twist_limits: [0.0; 2],
        swing_limits: [0.0; 2],
        linear_give: Give::default(),
        twist_give: Give::default(),
        swing_give: Give::default(),
        linear_drives: [still; 3],
        twist_drive: still,
        swing_drive: still,
        target_position: [0.0; 3],
        collide_connected: false,
        projection_distance: Some(PROJECTED_FROM),
        break_force: Some(HOLDS_UP_TO),
    }
}

impl Glue {
    pub(crate) fn of(level: &Level) -> Option<Self> {
        let is_glue = |part: &Part| matches!(part, Part::Glue);
        let mut nodes = level.tree.nodes.iter().zip(&level.added.bodies);
        let node = nodes.position(|(node, body)| body.is_some() && node.parts.iter().any(is_glue))?;
        Some(Self { node, joint: None })
    }
}

impl Brawl {
    pub(crate) fn is_glue(&self, body: BodyId) -> bool {
        let owner = self.device_bodies.get(&body).and_then(|device| self.devices.get(device));
        owner.is_some_and(|device| device.glue.is_some_and(|glue| device.level.node_of(body) == Some(glue.node)))
    }

    pub(crate) fn glue_to(&mut self, stage: &mut Stage, device_id: u64, other: BodyId) {
        if self.is_glue(other) {
            return;
        }
        let Some(device) = self.devices.get(&device_id) else { return };
        let Some(Glue { node, joint: None }) = device.glue else { return };
        let Some((body, there)) = device.bodies()[node].zip(self.object_of(&stage.scene, other)) else { return };
        let joint = stage.tie((body, &device.level.object_of(node)), Some((other, &there)), &firm());
        if let Some(glue) = self.devices.get_mut(&device_id).and_then(|device| device.glue.as_mut()) {
            glue.joint = Some((joint, other));
        }
    }

    pub(crate) fn tear_the_glue(&mut self, stage: &mut Stage) {
        for glue in self.devices.values_mut().filter_map(|device| device.glue.as_mut()) {
            if let Some((joint, _)) = glue.joint.filter(|(joint, _)| stage.scene.pull_on(*joint) > HOLDS_UP_TO) {
                stage.scene.remove_joint(joint);
                glue.joint = None;
            }
        }
    }

    pub(crate) fn pass_the_glue(&mut self, stage: &mut Stage) {
        for device in self.devices.values_mut() {
            let Some(glue) = &mut device.glue else { continue };
            glue.joint = glue.joint.filter(|(_, other)| stage.scene.is_here(*other));
            device.level.switch_colliders(stage, glue.node, glue.joint.is_none());
            if let Some((fighter, _)) = glue.joint.and_then(|(_, other)| self.owners.get(&other)) {
                self.fighters[*fighter].standing.gravity = 0.0;
            }
        }
    }
}

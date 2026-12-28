use sf_maps::{Drive, Give, Joint, Motion, Part};
use sf_physics::math::Vec3;
use sf_physics::unity::{Local, Object};
use sf_physics::{BodyId, JointId, Scene, Shape};
use sf_stage::Stage;

use crate::fighter::Brawl;

const HOLDS_UP_TO: f32 = 8000.0;

#[derive(Clone, Debug)]
pub(crate) struct Blob {
    body: BodyId,
    shapes: Vec<Shape>,
    held: Option<(JointId, BodyId)>,
    is_hidden: bool,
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

fn object(scene: &Scene, body: BodyId) -> Object {
    let pose = scene.bodies[body].pose();
    let scale = Vec3 { x: 1.0, y: 1.0, z: 1.0 };
    Object::new(Local { position: pose.position, rotation: pose.rotation, scale }, [])
}

impl Blob {
    pub(crate) fn of(parts: &[Part], body: Option<BodyId>, scene: &Scene) -> Option<Self> {
        let body = body.filter(|_| parts.iter().any(|part| matches!(part, Part::Glue)))?;
        let shapes = scene.shapes.iter().filter(|shape| shape.body == Some(body)).cloned().collect();
        Some(Self { body, shapes, held: None, is_hidden: false })
    }

    /// The engine leaves the inertia of a body as it is when its last collider goes.
    fn hide(&mut self, scene: &mut Scene) {
        let own = (0..scene.shapes.len()).filter(|shape| scene.shapes[*shape].body == Some(self.body));
        for shape in own.collect::<Vec<_>>() {
            scene.remove_shape(shape);
        }
        self.is_hidden = true;
    }

    fn show(&mut self, scene: &mut Scene) {
        for shape in &self.shapes {
            scene.add_shape(shape.clone());
        }
        self.is_hidden = false;
    }
}

impl Brawl {
    pub(crate) fn glue_to(&mut self, stage: &mut Stage, device: u64, other: BodyId) {
        let is_glue = |body: BodyId| {
            let owner = self.device_bodies.get(&body).and_then(|device| self.devices.get(device));
            owner.is_some_and(|device| device.blob.is_some())
        };
        if is_glue(other) {
            return;
        }
        let Some(blob) = self.devices.get_mut(&device).and_then(|device| device.blob.as_mut()) else { return };
        if blob.held.is_none() {
            let (own, there) = (object(&stage.scene, blob.body), object(&stage.scene, other));
            let joint = stage.tie((blob.body, &own), Some((other, &there)), &firm());
            blob.held = Some((joint, other));
        }
    }

    pub(crate) fn tear_the_glue(&mut self, stage: &mut Stage) {
        for blob in self.devices.values_mut().filter_map(|device| device.blob.as_mut()) {
            if let Some((joint, _)) = blob.held.filter(|(joint, _)| stage.scene.pull_on(*joint) > HOLDS_UP_TO) {
                stage.scene.remove_joint(joint);
                blob.held = None;
            }
        }
    }

    pub(crate) fn pass_the_glue(&mut self, stage: &mut Stage) {
        for blob in self.devices.values_mut().filter_map(|device| device.blob.as_mut()) {
            blob.held = blob.held.filter(|(_, other)| stage.scene.is_here(*other));
            match blob.held {
                Some((_, other)) => {
                    if !blob.is_hidden {
                        blob.hide(&mut stage.scene);
                    }
                    if let Some((fighter, _)) = self.owners.get(&other) {
                        self.fighters[*fighter].gravity = 0.0;
                    }
                }
                None if blob.is_hidden => blob.show(&mut stage.scene),
                None => {}
            }
        }
    }
}

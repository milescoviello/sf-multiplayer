use sf_physics::math::{Transform, Vec3, vec3};
use sf_physics::unity::{Local, pose_rotation};
use sf_stage::Stage;

use crate::anatomy::{Anatomy, Limb};
use crate::fighter::Fighter;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Type {
    Position,
    Rotation,
    PositionAndRotation,
}

#[derive(Clone, Copy, Debug)]
pub struct StayInDimension(pub Type);

impl StayInDimension {
    pub(crate) const OF_THE_HIP: Self = Self(Type::Position);

    /// The game writes the hip's place anew each frame, and the engine takes no notice unless that changes it.
    pub(crate) fn late_update(self, fighter: &Fighter, anatomy: &Anatomy, stage: &mut Stage) {
        if self.0 == Type::Rotation {
            return;
        }
        let hip = fighter.body(Limb::Hip);
        let object = stage.scene.local_of_the_object(hip);
        let Vec3 { y, z, .. } = fighter.holder.point(object.position);
        let position = fighter.holder.inverse_point(vec3(0.0, y, z));
        if position == object.position {
            return;
        }
        let scene = &mut stage.scene;
        let body = &mut scene.bodies[hip];
        let rotation = pose_rotation(body.pose().rotation);
        let place = fighter.holder.point(position);
        body.set_pose(&Transform { position: place, rotation });
        body.sleep.disturb();
        if body.is_kinematic {
            scene.lead(hip, place);
        }
        scene.start_smoothing_over(hip);
        scene.body_was_placed(hip);
        if let Some(stored) = scene.stored_places.get_mut(&hip) {
            stored.position = position;
        }
        let node = &anatomy.tree.nodes[anatomy.nodes[Limb::Hip as usize]];
        let there = Local { position, scale: Vec3::from_array(node.scale), ..object };
        stage.place_colliders(hip, node, &fighter.holder.holding(there));
    }
}

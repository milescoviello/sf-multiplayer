use sf_maps::{Drive, Give, Joint, Motion, Part};
use sf_physics::BodyId;
use sf_stage::{Level, Stage};

use super::Brawl;
use crate::blunt_collision::BluntCollision;

#[derive(Clone, Copy, Debug)]
pub struct AttachObject {
    pub limit: f32,
    pub spring: f32,
    pub other: Option<BodyId>,
}

impl AttachObject {
    pub(crate) fn of(level: &Level) -> Option<Self> {
        level.tree.nodes.iter().flat_map(|node| &node.parts).find_map(|part| match part {
            Part::AttachObject { limit, spring } => Some(Self { limit: *limit, spring: *spring, other: None }),
            _ => None,
        })
    }

    /// Unity hangs a joint that a script adds at the top of the object's mesh.
    pub fn attach(&mut self, other: BodyId, top: f32) -> Option<Joint> {
        const PROJECTED_FROM: f32 = 0.1;
        if self.other.is_some() {
            return None;
        }
        self.other = Some(other);
        let still = Drive { spring: 0.0, damper: 0.0, max_force: f32::MAX };
        Some(Joint {
            file_order: 0,
            connected: None,
            anchor: [0.0, top, 0.0],
            connected_anchor: [0.0; 3],
            finds_connected_anchor: true,
            axis: [1.0, 0.0, 0.0],
            secondary_axis: [0.0, 1.0, 0.0],
            linear: [Motion::Limited; 3],
            angular: [Motion::Free; 3],
            linear_limit: self.limit,
            twist_limits: [0.0; 2],
            swing_limits: [0.0; 2],
            linear_give: Give { spring: self.spring, damper: 0.0 },
            twist_give: Give::default(),
            swing_give: Give::default(),
            linear_drives: [still; 3],
            twist_drive: still,
            swing_drive: still,
            target_position: [0.0; 3],
            collide_connected: false,
            projection_distance: Some(PROJECTED_FROM),
            break_force: None,
        })
    }
}

impl Brawl {
    pub(crate) fn strike_with(
        &mut self,
        stage: &mut Stage,
        (device_id, body): (u64, BodyId),
        (other, player): (BodyId, Option<usize>),
    ) {
        const ATTACH: &str = "Attach";
        const HALF_OF_A_SPHERE: f32 = 0.5;
        let Some(there) = self.object_of(&stage.scene, other) else { return };
        let Some(device) = self.devices.get_mut(&device_id) else { return };
        let Some((node, by)) = device.level.node_of(body).zip(device.by) else { return };
        let blunt = BluntCollision::of(&device.level.tree.nodes[node].parts, by);
        if blunt.and_then(|own| own.on_collision_enter(true, player)) != Some(ATTACH) {
            return;
        }
        let own = device.level.object_of(node);
        let top = own.top_of_its_mesh(HALF_OF_A_SPHERE);
        if let Some(joint) = device.attach_object.as_mut().and_then(|attach| attach.attach(other, top)) {
            stage.tie((body, &own), Some((other, &there)), &joint);
        }
    }
}

#[cfg(test)]
mod tests {
    use sf_maps::{Joint, Motion};
    use sf_physics::math::{Vec3, vec3};

    use super::AttachObject;
    use crate::answers::{Answers, compare, list};
    use crate::dice::Dice;

    fn spot(dice: &mut Dice) -> Vec3 {
        let y = (dice.roll(33) as f32 - 16.0) / 8.0;
        vec3(0.0, y, (dice.roll(33) as f32 - 16.0) / 4.0)
    }

    fn word(value: f32) -> String {
        format!("{:08x}", (value + 0.0).to_bits())
    }

    fn words(value: Vec3) -> String {
        value.to_array().map(word).join(",")
    }

    fn share(dice: &mut Dice, parts: f32) -> f32 {
        dice.roll(17) as f32 / parts
    }

    fn tell_the_motions(joint: &Joint, told: &mut Answers) {
        let number = |motion: Motion| match motion {
            Motion::Locked => 0,
            Motion::Limited => 1,
            Motion::Free => 2,
        };
        for (kind, motions) in [("", joint.linear), ("angular", joint.angular)] {
            for (axis, motion) in ["X", "Y", "Z"].into_iter().zip(motions) {
                let axis = if kind.is_empty() { axis.to_lowercase() } else { axis.into() };
                told.say(format_args!("{kind}{axis}Motion {}", number(motion)));
            }
        }
    }

    #[test]
    fn a_ball_is_chained_to_the_first_it_is_told_of() {
        compare("AttachObject", |dice, told| {
            dice.roll(1_000_000);
            let has_a_line = dice.chance();
            let mut own = AttachObject { limit: share(dice, 8.0), spring: share(dice, 2.0), other: None };
            for _ in 0..12 {
                let ball = spot(dice);
                let others = [spot(dice), spot(dice)];
                let joint = if dice.one_in(4) { own.attach(dice.roll(2) as usize, 0.5) } else { None };
                if let Some(joint) = joint {
                    tell_the_motions(&joint, told);
                    told.say(format_args!("limit {}", list([joint.linear_limit, 0.0, 0.0].map(word))));
                    told.say(format_args!(
                        "spring {}",
                        list([joint.linear_give.spring, joint.linear_give.damper].map(word))
                    ));
                    told.say(format_args!("projectionMode {}", i32::from(joint.projection_distance.is_some())));
                }
                let line = own.other.filter(|_| has_a_line).map(|other| [ball, others[other]]);
                for (index, end) in line.into_iter().flatten().enumerate() {
                    told.say(format_args!("line {index} {}", words(end)));
                }
                let other = own.other.map_or("free", |other| ["one", "two"][other]);
                told.say(format_args!("{other} {}", i32::from(own.other.is_some())));
            }
        });
    }
}

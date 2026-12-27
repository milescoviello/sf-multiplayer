use std::f32::consts::TAU;

use glam::{Affine3A, Quat, Vec2, Vec3, Vec3A};
use sf_maps::Curve;
use sf_maps::draw::{Look, Scene};
use sf_maps::evaluate;

use crate::place::{Placed, facing};

const ROUNDING: usize = 20;
const LEG_SPREAD: f32 = 0.2;
const ARM_SPREAD: f32 = 0.35;

struct Limb {
    through: Vec<usize>,
    width: f32,
    width_along: Curve,
}

struct Head {
    node: usize,
    follows: usize,
    sprite: usize,
}

struct Swing {
    nodes: Vec<usize>,
    around: Vec3,
    turn: Quat,
}

struct Arm {
    shoulder: usize,
    elbow: Vec<usize>,
    hand: Vec<usize>,
    lengths: [f32; 2],
}

struct Aim {
    follows: usize,
    target: Affine3A,
}

pub struct Held {
    pub weapon: u8,
    pub place: Affine3A,
}

pub struct Figure {
    placed: Placed,
    aim: Option<Aim>,
    right_arm: Option<Arm>,
    grips: Vec<Vec3>,
    limbs: Vec<Limb>,
    head: Option<Head>,
    bodies: Vec<usize>,
    swings: Vec<Swing>,
}

#[derive(Default)]
pub struct Outline {
    pub corners: Vec<Vec2>,
    pub triangles: Vec<[u32; 3]>,
}

impl Outline {
    fn add(&mut self, corners: &[Vec2], triangles: impl IntoIterator<Item = [u32; 3]>) {
        let first = self.corners.len() as u32;
        self.corners.extend(corners);
        self.triangles.extend(triangles.into_iter().map(|corner| corner.map(|index| index + first)));
    }

    fn disc(&mut self, center: Vec2, radius: f32) {
        let mut corners = vec![center];
        corners
            .extend((0..ROUNDING).map(|step| center + Vec2::from_angle(step as f32 / ROUNDING as f32 * TAU) * radius));
        let last = ROUNDING as u32;
        self.add(&corners, (1..=last).map(|corner| [0, corner, corner % last + 1]));
    }

    fn band(&mut self, [from, to]: [Vec2; 2], [start, end]: [f32; 2]) {
        let side = (to - from).normalize_or_zero().perp();
        let corners = [from + side * start, from - side * start, to - side * end, to + side * end];
        self.add(&corners, [[0, 1, 2], [0, 2, 3]]);
    }

    pub fn line(&mut self, points: &[Vec2], round: bool, half_width: impl Fn(f32) -> f32) {
        let whole: f32 = points.windows(2).map(|pair| pair[0].distance(pair[1])).sum();
        let mut gone = 0.0;
        for pair in points.windows(2) {
            let next = gone + pair[0].distance(pair[1]);
            let widths = [gone, next].map(|way| half_width(if whole > 0.0 { way / whole } else { 0.0 }));
            self.band([pair[0], pair[1]], widths);
            if round {
                self.disc(pair[0], widths[0]);
                self.disc(pair[1], widths[1]);
            }
            gone = next;
        }
    }
}

fn named(scene: &Scene, name: &str) -> Option<usize> {
    scene.nodes.iter().position(|node| node.name == name)
}

impl Figure {
    pub fn new(scene: &Scene) -> Self {
        let placed = Placed::of(scene);
        let drawn = scene.lines.iter().filter(|(node, look)| placed.shown[*node] && !look.through.is_empty());
        let limbs = drawn.map(|(_, look)| Limb {
            through: look.through.clone(),
            width: look.width,
            width_along: look.width_along.clone(),
        });
        let head = named(scene, "headRenderer").and_then(|node| {
            let drawable = scene.drawables.iter().find(|drawable| drawable.node == node)?;
            let Look::Sprite(look) = &drawable.look else { return None };
            Some(Head { node, follows: named(scene, "Head")?, sprite: look.sprite? })
        });
        let bodies = named(scene, "Rigidbodies").map_or_else(Vec::new, |parent| {
            (0..scene.nodes.len()).filter(|node| scene.nodes[*node].parent == Some(parent)).collect()
        });
        let aim = named(scene, "AimBase").zip(named(scene, "AimTarget")).zip(named(scene, "Neck"));
        let aim = aim.map(|((base, target), follows)| Aim {
            follows,
            target: placed.world[base].inverse() * placed.world[target],
        });
        let limbs = limbs.collect();
        let swings = standing(scene, &placed);
        let (right_arm, grips) = (right_arm(scene, &placed), grips(scene));
        Self { placed, aim, right_arm, grips, limbs, head, bodies, swings }
    }

    pub fn hold(&self, pose: &mut [Affine3A], aim: [f32; 2], weapon: u8) -> Option<Held> {
        const BEFORE_THE_AIM: f32 = 0.05;
        let (hold, grip) = (self.aim.as_ref()?, self.grips.get(usize::from(weapon))?);
        let around = Affine3A::from_rotation_translation(facing(aim.into()), pose[hold.follows].translation.into());
        let place = around * hold.target * Affine3A::from_translation(Vec3::Z * BEFORE_THE_AIM);
        if let Some(arm) = &self.right_arm {
            arm.reach(pose, place.transform_point3(*grip));
        }
        Some(Held { weapon, place })
    }

    pub fn standing_at(&self, middle: [f32; 2]) -> Vec<Affine3A> {
        let pose = self.placed.changed(|index, placed| {
            let Some(swing) = self.swings.iter().find(|swing| swing.nodes.contains(&index)) else { return placed };
            let around = Affine3A::from_translation(swing.around);
            around * Affine3A::from_quat(swing.turn) * around.inverse() * placed
        });
        let sum: Vec3 = self.bodies.iter().map(|body| Vec3::from(pose[*body].translation)).sum();
        let now = sum / self.bodies.len().max(1) as f32;
        let shift = Affine3A::from_translation(Vec3::new(0.0, middle[0] - now.y, middle[1] - now.z));
        pose.into_iter().map(|placed| shift * placed).collect()
    }

    pub fn outline(&self, pose: &[Affine3A]) -> Outline {
        let mut outline = Outline::default();
        for limb in &self.limbs {
            let points: Vec<Vec2> = limb
                .through
                .iter()
                .map(|node| Vec2::new(pose[*node].translation.z, pose[*node].translation.y))
                .collect();
            outline.line(&points, true, |way| limb.width * evaluate(&limb.width_along, way) / 2.0);
        }
        outline
    }

    pub fn head_sprite(&self) -> Option<usize> {
        self.head.as_ref().map(|head| head.sprite)
    }

    pub fn head(&self, pose: &[Affine3A]) -> Option<Affine3A> {
        let head = self.head.as_ref()?;
        let mut placed = pose[head.node];
        placed.translation = pose[head.follows].translation;
        Some(placed)
    }
}

impl Arm {
    fn reach(&self, pose: &mut [Affine3A], hand: Vec3) {
        let shoulder = Vec3::from(pose[self.shoulder].translation);
        let [upper, lower] = self.lengths;
        let away = hand - shoulder;
        let distance = away.length().clamp((upper - lower).abs().max(f32::EPSILON), upper + lower);
        let along = (upper * upper - lower * lower + distance * distance) / (2.0 * distance);
        let bend = (upper * upper - along * along).max(0.0).sqrt();
        let forward = away.normalize_or(Vec3::NEG_Y);
        let side = Vec3::X.cross(forward);
        let down = if side.y > 0.0 { -side } else { side };
        let elbow = shoulder + forward * along + down * bend;
        for (nodes, place) in [(&self.elbow, elbow), (&self.hand, hand)] {
            let shift = place - Vec3::from(pose[nodes[0]].translation);
            for node in nodes {
                pose[*node].translation += Vec3A::from(shift);
            }
        }
    }
}

fn right_arm(scene: &Scene, placed: &Placed) -> Option<Arm> {
    let [shoulder, elbow, hand] = ["Arm_Right", "Elbow_Right", "Hand_Right"].map(|name| named(scene, name));
    let (shoulder, elbow, hand) = (shoulder?, elbow?, hand?);
    let length = |from: usize, to: usize| placed.world[from].translation.distance(placed.world[to].translation);
    let whole = |top: usize| {
        let mut within = vec![top];
        for (node, data) in scene.nodes.iter().enumerate().skip(top + 1) {
            if data.parent.is_some_and(|parent| within.contains(&parent)) {
                within.push(node);
            }
        }
        within
    };
    let lengths = [length(shoulder, elbow), length(elbow, hand)];
    Some(Arm { shoulder, elbow: whole(elbow), hand: whole(hand), lengths })
}

pub fn held_weapons(scene: &Scene) -> impl Iterator<Item = usize> {
    let rack = named(scene, "Weapons");
    (0..scene.nodes.len()).filter(move |node| rack.is_some() && scene.nodes[*node].parent == rack)
}

fn grips(scene: &Scene) -> Vec<Vec3> {
    let first_part = |weapon: usize| scene.nodes.iter().find(|node| node.parent == Some(weapon));
    held_weapons(scene).map(|weapon| first_part(weapon).map_or(Vec3::ZERO, |part| part.position.into())).collect()
}

/// Stands in for the game's walking and balancing until the characters run here (#77). The file holds a T-pose along
/// the camera's direction, which would hide both arms.
fn standing(scene: &Scene, placed: &Placed) -> Vec<Swing> {
    let limb = |names: [&str; 3], top: &str, sideways: Option<Vec3>, spread: f32| {
        let nodes: Vec<usize> = names.iter().filter_map(|name| named(scene, name)).collect();
        let around = Vec3::from(placed.world[named(scene, top)?].translation);
        let down = Vec3::new(0.0, -spread.cos(), spread.sin());
        Some(Swing { nodes, around, turn: Quat::from_rotation_arc(sideways.unwrap_or(Vec3::NEG_Y), down) })
    };
    [
        limb(["Arm_Left", "Elbow_Left", "Hand_Left"], "Neck", Some(Vec3::NEG_X), -ARM_SPREAD),
        limb(["Arm_Right", "Elbow_Right", "Hand_Right"], "Neck", Some(Vec3::X), ARM_SPREAD),
        limb(["Leg_Left", "Knee_Left", ""], "Hip", None, -LEG_SPREAD),
        limb(["Leg_Right", "Knee_Right", ""], "Hip", None, LEG_SPREAD),
    ]
    .into_iter()
    .flatten()
    .collect()
}

#[cfg(test)]
mod tests {
    use glam::Vec2;

    use super::Outline;

    #[test]
    fn a_line_is_as_wide_as_its_curve_and_round_at_the_ends() {
        let mut outline = Outline::default();
        outline.line(&[Vec2::ZERO, Vec2::X * 4.0], true, |way| 0.5 + way / 2.0);
        let reach = |along: Vec2| outline.corners.iter().map(|corner| corner.dot(along)).fold(f32::MIN, f32::max);
        assert!((reach(Vec2::NEG_X) - 0.5).abs() < 1e-5 && (reach(Vec2::X) - 5.0).abs() < 1e-5);
        assert!((reach(Vec2::Y) - 1.0).abs() < 1e-5);
        assert!(outline.triangles.iter().flatten().all(|corner| (*corner as usize) < outline.corners.len()));
    }
}

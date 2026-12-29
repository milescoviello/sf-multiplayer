use std::f32::consts::TAU;

use glam::{Affine3A, Vec2, Vec3};
use sf_maps::Curve;
use sf_maps::draw::{Look, Scene};
use sf_maps::evaluate;

use crate::fight::Limbs;
use crate::place::Placed;

const ROUNDING: usize = 20;

struct Limb {
    through: Vec<usize>,
    width: f32,
    width_along: Curve,
}

struct Head {
    node: usize,
    sprite: usize,
}

pub struct Figure {
    placed: Placed,
    limbs: Vec<Limb>,
    hurt_material: Option<usize>,
    head: Option<Head>,
    bodies: Vec<usize>,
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
            Some(Head { node, sprite: look.sprite? })
        });
        let bodies = named(scene, "Rigidbodies").map_or_else(Vec::new, |parent| {
            (0..scene.nodes.len()).filter(|node| scene.nodes[*node].parent == Some(parent)).collect()
        });
        let limbs = limbs.collect();
        let hurt_material = scene.lines.iter().find_map(|(_, look)| look.hurt_material);
        Self { placed, limbs, hurt_material, head, bodies }
    }

    pub fn posed(&self, limbs: &Limbs) -> Vec<Affine3A> {
        self.placed.changed(|index, placed| {
            let Some(limb) = self.bodies.iter().position(|body| *body == index).and_then(|limb| limbs.get(limb)) else {
                return placed;
            };
            let (scale, ..) = placed.to_scale_rotation_translation();
            *limb * Affine3A::from_scale(scale)
        })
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

    pub fn hurt_material(&self) -> Option<usize> {
        self.hurt_material
    }

    pub fn head(&self, pose: &[Affine3A], at: Vec3) -> Option<Affine3A> {
        let mut placed = pose[self.head.as_ref()?.node];
        placed.translation = at.into();
        Some(placed)
    }
}

pub fn in_hand(character: &Scene) -> Vec<Scene> {
    held_weapons(character)
        .map(|node| {
            let needed = character.needed_objects.get(&node).cloned().unwrap_or_default();
            character.copy_of_with_needed(node, &needed)
        })
        .collect()
}

pub fn held_weapons(scene: &Scene) -> impl Iterator<Item = usize> {
    let rack = named(scene, "Weapons");
    (0..scene.nodes.len()).filter(move |node| rack.is_some() && scene.nodes[*node].parent == rack)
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

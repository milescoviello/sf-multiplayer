use glam::{Affine3A, Vec2, Vec3};
use sf_maps::Curve;
use sf_maps::draw::{Look, Scene};
use sf_maps::evaluate;

use crate::fight::Limbs;
use crate::line::Line;
use crate::place::Placed;

struct Limb {
    through: Vec<usize>,
    width: f32,
    width_along: Curve,
    corner_vertices: i32,
    cap_vertices: i32,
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
    bodies: Vec<Option<usize>>,
}

#[derive(Default)]
pub struct Outline {
    pub corners: Vec<Vec2>,
    pub triangles: Vec<[u32; 3]>,
}

impl Outline {
    pub fn add(&mut self, other: Self) {
        let first = self.corners.len() as u32;
        self.corners.extend(other.corners);
        self.triangles.extend(other.triangles.into_iter().map(|corner| corner.map(|index| index + first)));
    }
}

fn named(scene: &Scene, name: &str) -> Option<usize> {
    scene.nodes.iter().position(|node| node.name == name)
}

impl Figure {
    pub fn new(scene: &Scene) -> Self {
        let placed = Placed::of(scene);
        let lines = scene.lines.iter().filter(|(node, look)| placed.shown[*node] && !look.through.is_empty());
        let lines: Vec<_> = lines.collect();
        let head_node = named(scene, "headRenderer");
        let needed = lines.iter().flat_map(|(_, look)| &look.through).copied().chain(head_node);
        let nodes = placed.with_what_is_above(needed);
        let place_of = |node: usize| nodes.binary_search(&node).ok();
        let limbs = lines.iter().map(|(_, look)| Limb {
            through: look.through.iter().filter_map(|node| place_of(*node)).collect(),
            width: look.width,
            width_along: look.width_along.clone(),
            corner_vertices: look.corner_vertices,
            cap_vertices: look.cap_vertices,
        });
        let head = head_node.and_then(|node| {
            let drawable = scene.drawables.iter().find(|drawable| drawable.node == node)?;
            let Look::Sprite(look) = &drawable.look else { return None };
            Some(Head { node: place_of(node)?, sprite: look.sprite? })
        });
        let bodies = named(scene, "Rigidbodies").map_or_else(Vec::new, |parent| {
            let bodies = (0..scene.nodes.len()).filter(|node| scene.nodes[*node].parent == Some(parent));
            bodies.map(place_of).collect()
        });
        let limbs = limbs.collect();
        let hurt_material = scene.lines.iter().find_map(|(_, look)| look.hurt_material);
        Self { placed: placed.only(&nodes), limbs, hurt_material, head, bodies }
    }

    pub fn posed(&self, limbs: &Limbs) -> Vec<Affine3A> {
        self.placed.changed(|index, placed| {
            let Some(limb) = self.bodies.iter().position(|body| *body == Some(index)).and_then(|limb| limbs.get(limb))
            else {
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
            let Limb { corner_vertices, cap_vertices, .. } = *limb;
            let line = Line { points: &points, corner_vertices, cap_vertices };
            outline.add(line.outline(|way| limb.width * evaluate(&limb.width_along, way) / 2.0));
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

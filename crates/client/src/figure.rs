use glam::{Affine3A, Vec2, Vec3};
use sf_maps::Curve;
use sf_maps::draw::{Look, Scene};

use crate::fight::Limbs;
use crate::line::Stroke;
use crate::place::Placed;
use crate::set_line_positions::{LineRenderer, SetLinePositions};

struct Limb {
    layer: (i16, i16),
    through: Vec<usize>,
    dmg_mat: Option<usize>,
    width: f32,
    width_along: Curve,
    corner_vertices: i32,
    cap_vertices: i32,
}

pub struct Head {
    node: usize,
    pub sprite: usize,
    pub material: usize,
    pub layer: (i16, i16),
}

pub struct Figure {
    placed: Placed,
    limbs: Vec<Limb>,
    hurt_material: Option<usize>,
    pub head: Option<Head>,
    bodies: Vec<Option<usize>>,
}

#[derive(Default)]
pub struct Outline {
    pub corners: Vec<Vec2>,
    pub places_in_the_texture: Vec<Vec2>,
    pub triangles: Vec<[u32; 3]>,
    pub middle: Vec2,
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
            layer: (look.layer, look.order),
            through: look.through.iter().filter_map(|node| place_of(*node)).collect(),
            dmg_mat: look.hurt_material,
            width: look.width,
            width_along: look.width_along.clone(),
            corner_vertices: look.corner_vertices,
            cap_vertices: look.cap_vertices,
        });
        let head = head_node.and_then(|node| {
            let drawable = scene.drawables.iter().find(|drawable| drawable.node == node)?;
            let Look::Sprite(look) = &drawable.look else { return None };
            let material = drawable.materials.first().copied().flatten()?;
            let layer = (drawable.layer, drawable.order);
            Some(Head { node: place_of(node)?, sprite: look.sprite?, material, layer })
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

    pub fn lines(
        &self,
        pose: &[Affine3A],
        material: usize,
        shows_damage: bool,
    ) -> impl Iterator<Item = ((i16, i16), Stroke<'_>)> {
        self.limbs.iter().map(move |limb| {
            let Limb { corner_vertices, cap_vertices, dmg_mat, .. } = *limb;
            let own = SetLinePositions { transforms: &limb.through, dmg_mat };
            let LineRenderer { positions, shared_material } =
                own.update(Some(material), shows_damage, |node| pose[node].translation.into());
            let Limb { layer, width, width_along, .. } = limb;
            let (material, points, width) = (shared_material, positions, *width);
            (*layer, Stroke { material, points, corner_vertices, cap_vertices, width, width_along })
        })
    }

    pub fn hurt_material(&self) -> Option<usize> {
        self.hurt_material
    }

    pub fn head_at(&self, pose: &[Affine3A], at: Vec3) -> Option<Affine3A> {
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

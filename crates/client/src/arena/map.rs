use std::collections::HashMap;

use glam::{Affine3A, Vec3};
use sf_characters::MAP;
use sf_maps::{GameMap, Node, NodeId, Part};
use sf_physics::ShapeId;
use sf_stage::Guided;

use super::Arena;
use crate::net::MovedObject;
use crate::walls::Thing;

const NO_INDEX: u16 = u16::MAX;

#[derive(Default)]
pub(super) struct LiveMap {
    places_in_file: Vec<NodeId>,
    guided: Vec<Guided>,
}

fn local(node: &Node) -> Affine3A {
    let turn = glam::Quat::from_array(node.rotation);
    Affine3A::from_scale_rotation_translation(node.scale.into(), turn, node.position.into())
}

fn index_of(node: &Node) -> Option<u16> {
    let index = node.parts.iter().find_map(|part| match part {
        Part::Synced(object) => Some(object.index),
        Part::Destructible(piece) => Some(piece.index),
        _ => None,
    });
    index.filter(|index| *index != NO_INDEX)
}

impl Arena {
    /// The weapons that lie on a map are kept with all the others.
    pub(super) fn bring_in(&mut self, map: &GameMap) {
        let mut tree = map.tree.clone();
        for node in &mut tree.nodes {
            node.active &= !node.parts.iter().any(|part| matches!(part, Part::WeaponPickup { .. }));
        }
        self.brawl.enter(&mut self.stage, &tree);
        self.brawl.bring_the_map_in(&mut self.stage);
        let guided = self.brawl.levels.get_mut(&MAP).map(|level| level.hold_what_the_host_moves(&mut self.stage));
        self.map = LiveMap { places_in_file: map.places_in_file.clone(), guided: guided.unwrap_or_default() };
    }

    pub fn move_objects(&mut self, objects: impl IntoIterator<Item = MovedObject>) {
        let Some(level) = self.brawl.levels.get(&MAP) else { return };
        for MovedObject { index, position, up } in objects {
            for guided in self.map.guided.iter_mut().filter(|guided| guided.index == index) {
                guided.hear(level, position, up, self.clock);
            }
        }
    }

    pub(super) fn guide_the_map(&mut self, seconds: f32) {
        let Some(level) = self.brawl.levels.get_mut(&MAP) else { return };
        self.map.guided.iter().for_each(|guided| guided.go_on(level, &mut self.stage, seconds));
    }

    pub fn map_places(&self) -> HashMap<usize, Affine3A> {
        let Some(level) = self.brawl.levels.get(&MAP) else { return HashMap::new() };
        let nodes = &level.tree.nodes;
        let place = |node: usize| {
            let above = std::iter::successors(Some(node), |node| nodes[*node].parent.map(|parent| parent as usize));
            above.fold(Affine3A::IDENTITY, |place, node| {
                let shown = if nodes[node].active { Vec3::ONE } else { Vec3::ZERO };
                local(&nodes[node]) * Affine3A::from_scale(shown) * place
            })
        };
        self.map.places_in_file.iter().enumerate().map(|(node, in_file)| (*in_file as usize, place(node))).collect()
    }

    pub fn thing_of(&self, shape: ShapeId) -> Option<Thing> {
        let level = self.brawl.levels.get(&MAP)?;
        let body = self.stage.scene.shapes.get(shape)?.body?;
        let nodes = &level.tree.nodes;
        let mut above =
            std::iter::successors(level.node_of(body), |node| nodes[*node].parent.map(|parent| parent as usize));
        let index = above.find_map(|node| index_of(&nodes[node]))?;
        Some(Thing { index, mass: Some(self.stage.scene.bodies[body].mass) })
    }
}

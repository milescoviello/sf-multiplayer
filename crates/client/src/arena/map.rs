use std::collections::{BTreeSet, HashMap};

use glam::{Affine3A, Vec2, Vec3};
use sf_characters::{MAP, News};
use sf_maps::{GameMap, Node, NodeId, Part};
use sf_physics::math::{Quat, vec3};
use sf_physics::unity::{Local, Object};
use sf_physics::{Body, BodyId, ShapeId};
use sf_stage::{Guided, Happening, Level, Look, MapSound};

use super::Arena;
use crate::net::{BrokenPiece, MovedObject, Platform};
use crate::place::matrix_of;

const NO_INDEX: u16 = u16::MAX;

#[derive(Default)]
pub(super) struct LiveMap {
    places_in_file: Vec<NodeId>,
    guided: Vec<Guided>,
    platforms: Vec<(usize, [f32; 2])>,
    sounds: Vec<MapSound>,
}

fn local(node: &Node) -> Local {
    let [x, y, z, w] = node.rotation;
    let at = |[x, y, z]: [f32; 3]| vec3(x, y, z);
    Local { position: at(node.position), rotation: Quat { x, y, z, w }, scale: at(node.scale) }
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
    pub(super) fn bring_in(&mut self, map: &GameMap) {
        let mut tree = map.tree.clone();
        for node in &mut tree.nodes {
            node.active &= !node.parts.iter().any(|part| matches!(part, Part::WeaponPickup { .. }));
        }
        self.brawl.enter(&mut self.stage, &tree);
        let platforms = self.brawl.levels.get(&MAP).map(Level::keys_of_the_platforms).unwrap_or_default();
        let others = self.bodies_of_others();
        self.brawl.bring_the_map_in(&mut self.stage);
        for (id, body) in others {
            self.stage.scene.place(id, &body.pose());
            self.stage.scene.bodies[id] = body;
        }
        let guided = self.brawl.levels.get_mut(&MAP).map(|level| level.hold_what_the_host_moves(&mut self.stage));
        let places_in_file = map.places_in_file.clone();
        self.map = LiveMap { places_in_file, guided: guided.unwrap_or_default(), platforms, sounds: vec![] };
    }

    fn bodies_of_others(&self) -> Vec<(BodyId, Body)> {
        let bodies = &self.stage.scene.bodies;
        let of_the_map: BTreeSet<BodyId> = self.brawl.levels.values().flat_map(Level::bodies).collect();
        let is_other = |id: &BodyId| self.stage.scene.is_here(*id) && !of_the_map.contains(id);
        (0..bodies.len()).filter(is_other).map(|id| (id, bodies[id])).collect()
    }

    pub fn move_objects(&mut self, objects: impl IntoIterator<Item = MovedObject>) {
        let Some(level) = self.brawl.levels.get(&MAP) else { return };
        for MovedObject { index, position, up } in objects {
            for guided in self.map.guided.iter_mut().filter(|guided| guided.index == index) {
                guided.hear(level, position, up, self.clock);
            }
        }
    }

    pub fn hear_the_platforms(&mut self, told: &[Platform]) {
        let Some(level) = self.brawl.levels.get_mut(&MAP) else { return };
        for Platform { key, state } in told {
            for (node, _) in self.map.platforms.iter().filter(|(_, own)| own.map(f32::to_bits) == key.map(f32::to_bits))
            {
                level.follow_the_host(&mut self.stage, *node, state);
            }
        }
    }

    pub fn hear_a_map_info(&mut self, info: &[u8]) {
        if let Some(level) = self.brawl.levels.get_mut(&MAP) {
            level.hear_a_map_info(&mut self.stage, info);
        }
    }

    pub fn break_a_piece(&mut self, BrokenPiece { index, force, multiplier }: BrokenPiece) {
        let Some(level) = self.brawl.levels.get_mut(&MAP) else { return };
        if let Some(node) = level.tree.nodes.iter().position(|node| index_of(node) == Some(index)) {
            level.break_at(&mut self.stage, node, vec3(0.0, force.x, force.y), multiplier);
        }
    }

    pub fn take_broken_pieces(&mut self) -> Vec<BrokenPiece> {
        let news = std::mem::take(&mut self.brawl.news);
        let Some(level) = self.brawl.levels.get(&MAP) else { return Vec::new() };
        let sounds = &mut self.map.sounds;
        let broken = news.into_iter().filter_map(|news| match news {
            News::Happened { level: MAP, what: Happening::Heard(sound) } => {
                sounds.push(sound);
                None
            }
            News::Happened { level: MAP, what: Happening::Break { node, force, multiplier } } => {
                let index = index_of(&level.tree.nodes[node])?;
                Some(BrokenPiece { index, force: Vec2::new(force.y, force.z), multiplier })
            }
            _ => None,
        });
        broken.collect()
    }

    pub fn take_sounds_of_the_map(&mut self) -> Vec<MapSound> {
        std::mem::take(&mut self.map.sounds)
    }

    pub fn plays_here(&mut self, slot: u8) {
        let own = self.fighter_of(slot);
        if let Some(level) = self.brawl.levels.get_mut(&MAP) {
            level.plays_here = own;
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
            let above = || std::iter::successors(Some(node), |node| nodes[*node].parent.map(|parent| parent as usize));
            let shown = if above().all(|node| nodes[node].active) { Vec3::ONE } else { Vec3::ZERO };
            let object = Object::new(local(&nodes[node]), above().skip(1).map(|node| local(&nodes[node])));
            matrix_of(&object) * Affine3A::from_scale(shown)
        };
        self.map.places_in_file.iter().enumerate().map(|(node, in_file)| (*in_file as usize, place(node))).collect()
    }

    pub fn map_looks(&self) -> HashMap<usize, Look> {
        let looks = self.brawl.levels.get(&MAP).into_iter().flat_map(|level| &level.looks);
        looks.map(|(node, look)| (self.map.places_in_file[*node] as usize, *look)).collect()
    }

    pub fn index_of_what_has(&self, shape: ShapeId) -> Option<u16> {
        let level = self.brawl.levels.get(&MAP)?;
        let body = self.stage.scene.shapes.get(shape)?.body?;
        let nodes = &level.tree.nodes;
        let mut above =
            std::iter::successors(level.node_of(body), |node| nodes[*node].parent.map(|parent| parent as usize));
        above.find_map(|node| index_of(&nodes[node]))
    }
}

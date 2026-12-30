use sf_maps::{Node, NodeId, Part};
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::script::{angle_degrees, direction, length, turn_vector};
use sf_physics::unity::Object;

use crate::level::{Level, State};
use crate::scripts::EnableObjectsPerPlayer;
use crate::{Stage, from_the_leaves, is_under, local, object};

const NO_INDEX: u16 = u16::MAX;
const UP: Vec3 = Vec3 { x: 0.0, y: 1.0, z: 0.0 };

#[derive(Clone, Debug)]
pub struct Guided {
    pub index: u16,
    node: usize,
    way: Vec3,
    speed: f32,
    up: Vec3,
    turns_by_degrees: f32,
    heard_at: f64,
    is_moving: bool,
}

impl Guided {
    fn new((index, node): (u16, usize)) -> Self {
        let (way, up) = (Vec3::ZERO, UP);
        Self { index, node, way, speed: 0.0, up, turns_by_degrees: 0.0, heard_at: 0.0, is_moving: false }
    }

    pub fn hear(&mut self, level: &Level, [y, z]: [f32; 2], [up_y, up_z]: [f32; 2], now: f64) {
        let seconds = (now - std::mem::replace(&mut self.heard_at, now)) as f32;
        let place = level.place_of(self.node);
        self.way = vec3(0.0, y, z) - place.position;
        self.up = vec3(0.0, up_y, up_z);
        if seconds > 0.0 {
            self.speed = length(self.way) / seconds;
            self.turns_by_degrees = angle_degrees(turn_vector(place.rotation, UP), self.up) / seconds;
        } else {
            self.speed = 0.0;
            self.turns_by_degrees = 0.0;
        }
        self.is_moving = true;
    }

    pub fn go_on(&self, level: &mut Level, stage: &mut Stage, seconds: f32) {
        const RADIANS_FOR_A_DEGREE: f32 = 0.01;
        if !self.is_moving {
            return;
        }
        let Transform { position, rotation } = level.place_of(self.node);
        let up =
            turned_toward(turn_vector(rotation, UP), self.up, self.turns_by_degrees * RADIANS_FOR_A_DEGREE * seconds);
        let position = position + direction(self.way) * self.speed * seconds;
        level.carry(stage, self.node, &Transform { position, rotation: standing(up) });
    }
}

fn turned_toward(from: Vec3, to: Vec3, at_most: f32) -> Vec3 {
    let [from, to] = [from, to].map(|up| up.z.atan2(up.y));
    let whole = std::f32::consts::TAU;
    let missing = (to - from + 1.5 * whole).rem_euclid(whole) - 0.5 * whole;
    let (up, along) = (from + missing.clamp(-at_most, at_most)).sin_cos();
    vec3(0.0, along, up)
}

fn standing(up: Vec3) -> Quat {
    let (sine, cosine) = (0.5 * up.z.atan2(up.y)).sin_cos();
    Quat { x: sine, y: 0.0, z: 0.0, w: cosine }
}

impl State {
    fn read_like(self, told: &[u8]) -> Option<Self> {
        Some(match self {
            Self::Ghost { .. } => Self::Ghost { is_on: *told.first()? == 1 },
            Self::Path { .. } => Self::Path { target: usize::from(*told.first()?) },
            Self::Pillar { .. } => Self::Pillar { value: f32::from_le_bytes(told.try_into().ok()?) },
            Self::Animation { .. } => Self::Animation { seconds: f32::from_le_bytes(told.try_into().ok()?) },
        })
    }
}

/// The game looks platforms up by this key, so it has to come out with the same bits on every machine.
fn rounded_key(place: Vec3) -> [f32; 2] {
    let quantum = 1.0 / 0.01_f32;
    [place.y, place.z].map(|value| (value * quantum).round_ties_even() / quantum)
}

impl Level {
    pub fn keys_of_the_platforms(&self) -> Vec<(usize, [f32; 2])> {
        let platforms = self.states().filter(|(_, state)| !matches!(state, State::Animation { .. }));
        platforms.map(|(node, _)| (node, rounded_key(self.place_of(node).position))).collect()
    }

    pub fn follow_the_host(&mut self, stage: &mut Stage, platform: usize, told: &[u8]) {
        self.run_at(stage, platform, 0.0, |script, moment| {
            if let Some(state) = script.get_data().and_then(|state| state.read_like(told)) {
                script.set_data(state, moment);
            }
        });
    }

    pub fn hear_a_map_info(&mut self, stage: &mut Stage, info: &[u8]) {
        let Some((length, told)) = info.split_first() else { return };
        let is_meant = |own: &Node| own.name.encode_utf16().count() == usize::from(*length);
        let meant: Vec<usize> = (0..self.tree.nodes.len()).filter(|node| is_meant(&self.tree.nodes[*node])).collect();
        for node in meant {
            for chosen in EnableObjectsPerPlayer::recieve_map_info(&self.tree.nodes[node], told) {
                self.set_active(stage, chosen, true, 0.0);
            }
            self.follow_the_host(stage, node, told);
        }
    }

    pub fn hold_what_the_host_moves(&mut self, stage: &mut Stage) -> Vec<Guided> {
        let is_moved_here = |part: &Part| matches!(part, Part::PathMover(_));
        let index = |part: &Part| match part {
            Part::Synced(object) if object.index != NO_INDEX => Some(object.index),
            _ => None,
        };
        let nodes = self.tree.nodes.iter().enumerate();
        let moved: Vec<(u16, usize)> = nodes
            .filter(|(_, own)| !own.parts.iter().any(is_moved_here))
            .filter_map(|(node, own)| Some((own.parts.iter().find_map(index)?, node)))
            .collect();
        for node in 0..self.tree.nodes.len() {
            if moved.iter().any(|(_, top)| is_under(&self.tree.nodes, node, *top)) {
                stage.set_kinematic(&mut self.tree, None, &mut self.added, (node, true));
            }
        }
        moved.into_iter().map(Guided::new).collect()
    }

    fn carry(&mut self, stage: &mut Stage, node: usize, place: &Transform) {
        let parent = self.tree.nodes[node].parent.map(|parent| object(&self.tree.nodes, None, parent as usize));
        let there = parent.unwrap_or_else(Object::world).local(place, local(&self.tree.nodes[node]).scale);
        stage.put(&mut self.tree, None, &self.added, (node, there));
    }

    pub fn leave(mut self, stage: &mut Stage) {
        self.give_up_what_has_no_body(stage);
        self.set_active(stage, 0, false, 0.0);
    }

    /// When the engine destroys a tree it gives up the fixed colliders before all bodies, and their numbers in that order.
    /// A copy of what is tied is the last below the same parent.
    fn give_up_what_has_no_body(&mut self, stage: &mut Stage) {
        for node in from_the_leaves(&self.tree.nodes, &self.added.ranks, 0) {
            let nodes = &self.tree.nodes;
            let copies = self.copies.extract_if(.., |tied, _| nodes[*tied].parent == Some(node as NodeId));
            copies.for_each(|(_, copy)| copy.leave(stage));
            stage.remove_colliders_without_a_body(&self.tree, &mut self.added, node);
        }
        self.take_the_copies_away(stage);
    }
}

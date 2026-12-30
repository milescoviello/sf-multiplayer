use sf_maps::{Node, Part, Tree};

use crate::level::Level;
use crate::{Stage, is_active, is_under};

struct Draw {
    node: usize,
    place: usize,
    between: [f32; 2],
}

/// The engine wakes every script of a map before it starts the first one, so their draws come in the order of the file.
/// What is copied wakes from the last one to the first.
fn in_the_order_of_waking(nodes: &[Node], wakes: impl Fn(usize) -> bool, is_a_scene: bool) -> Vec<Draw> {
    let mut parts: Vec<(i64, Draw)> = Vec::new();
    for (node, own) in nodes.iter().enumerate().filter(|(node, _)| wakes(*node)) {
        for (place, part) in own.parts.iter().enumerate() {
            let file_order = own.file_orders.get(place).copied().unwrap_or_default();
            parts.extend(draws_when_it_awakes(part).map(|between| (file_order, Draw { node, place, between })));
        }
    }
    parts.sort_by_key(|(file_order, _)| *file_order);
    if !is_a_scene {
        parts.reverse();
    }
    parts.into_iter().map(|(_, draw)| draw).collect()
}

pub fn draws_of_a_copy(tree: &Tree) -> Vec<[f32; 2]> {
    let draws = in_the_order_of_waking(&tree.nodes, |node| is_active(&tree.nodes, node), false);
    draws.into_iter().map(|draw| draw.between).collect()
}

impl Level {
    pub(crate) fn draw_for_those_who_awake(&mut self, stage: &mut Stage, under: usize) {
        let nodes = &self.tree.nodes;
        let wakes = |node: usize| is_under(nodes, node, under) && is_active(nodes, node) && !self.has_been_on[node];
        for Draw { node, place, between } in in_the_order_of_waking(nodes, wakes, self.is_loading_a_scene) {
            let drawn = self.luck.draw(&mut stage.random, node, between);
            self.drawn_when_awake.insert((node, place), drawn);
        }
    }
}

fn draws_when_it_awakes(part: &Part) -> Option<[f32; 2]> {
    match part {
        Part::CodeAnimation(own) => Some([0.0, own.random_duration]),
        Part::RandomValue { min, max } | Part::RandomPitch { min, max } => Some([*min, *max]),
        Part::RandomSize { between, .. } => Some(*between),
        _ => None,
    }
}

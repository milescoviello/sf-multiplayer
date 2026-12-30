use std::collections::BTreeMap;

use sf_maps::{Node, Part, Tree, UnityRandom};

use crate::level::Level;
use crate::{Stage, is_active, is_under};

struct Draw<T> {
    node: usize,
    place: usize,
    drawn: T,
}

/// The engine wakes every script of a map before it starts the first one, so their draws come in the order of the file.
/// What is copied wakes from the last one to the first.
fn in_the_order_of_waking<T>(
    nodes: &[Node],
    wakes: impl Fn(usize) -> bool,
    is_a_scene: bool,
    draws: impl Fn(&Part) -> Option<T>,
) -> Vec<Draw<T>> {
    let mut parts: Vec<(i64, Draw<T>)> = Vec::new();
    for (node, own) in nodes.iter().enumerate().filter(|(node, _)| wakes(*node)) {
        for (place, part) in own.parts.iter().enumerate() {
            let file_order = own.file_orders.get(place).copied().unwrap_or_default();
            parts.extend(draws(part).map(|drawn| (file_order, Draw { node, place, drawn })));
        }
    }
    parts.sort_by_key(|(file_order, _)| *file_order);
    if !is_a_scene {
        parts.reverse();
    }
    parts.into_iter().map(|(_, draw)| draw).collect()
}

pub fn draws_of_a_copy(tree: &Tree) -> Vec<[f32; 2]> {
    let wakes = |node| is_active(&tree.nodes, node);
    let draws = in_the_order_of_waking(&tree.nodes, wakes, false, draws_when_it_awakes);
    draws.into_iter().map(|draw| draw.drawn).collect()
}

impl Level {
    pub(crate) fn draw_for_those_who_awake(&mut self, stage: &mut Stage, under: usize) {
        for Draw { node, place, drawn: between } in self.of_those_who_wake(under, draws_when_it_awakes) {
            let drawn = self.luck.draw(&mut stage.random, node, between);
            self.drawn_when_awake.insert((node, place), drawn);
        }
    }

    /// The scripts are made in the order of the tree, but the engine starts them in the order in which they update.
    pub(crate) fn set_the_draws_of_the_start_aside(&self, stage: &mut Stage, under: usize) -> SetAside {
        if self.luck.is_told() {
            return SetAside::default();
        }
        let set_aside =
            self.of_those_who_wake(under, |part| draws_when_it_starts(part, self.is_guest)).into_iter().map(|draw| {
                let random = stage.random.clone();
                stage.random.skip(draw.drawn);
                ((draw.node, draw.place), random)
            });
        set_aside.collect()
    }

    fn of_those_who_wake<T>(&self, under: usize, draws: impl Fn(&Part) -> Option<T>) -> Vec<Draw<T>> {
        let nodes = &self.tree.nodes;
        let wakes = |node: usize| is_under(nodes, node, under) && is_active(nodes, node) && !self.has_been_on[node];
        in_the_order_of_waking(nodes, wakes, self.is_loading_a_scene, draws)
    }
}

pub(crate) type SetAside = BTreeMap<(usize, usize), UnityRandom>;

fn draws_when_it_starts(part: &Part, is_guest: bool) -> Option<usize> {
    match part {
        Part::ObjectSpawner { .. } => Some(1),
        Part::PlayRandomClip { clips } => Some(usize::from(*clips != 0)),
        Part::RandomMaterial { possible_materials } => Some(usize::from(*possible_materials != 0)),
        Part::RandomObjects { .. } if !is_guest => Some(3),
        Part::RandomVariation { .. } => Some(4),
        _ => None,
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

#[cfg(test)]
mod tests {
    use sf_maps::{Node, Part};

    use super::{Draw, draws_when_it_awakes, in_the_order_of_waking};

    #[test]
    fn a_map_wakes_in_the_order_of_its_file_and_a_copy_from_the_last_to_the_first() {
        let node = |file_orders: Vec<i64>| Node {
            name: "Random".into(),
            parent: None,
            active: true,
            layer: 0,
            position: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            parts: file_orders.iter().map(|_| Part::RandomValue { min: 0.0, max: 1.0 }).collect(),
            file_orders,
        };
        let nodes = [node(vec![30, 10]), node(vec![20]), node(vec![5])];
        let order = |is_a_scene: bool| {
            let draws = in_the_order_of_waking(&nodes, |node| node != 2, is_a_scene, draws_when_it_awakes).into_iter();
            draws.map(|Draw { node, place, .. }| (node, place)).collect::<Vec<_>>()
        };
        assert_eq!(order(true), [(0, 1), (1, 0), (0, 0)]);
        assert_eq!(order(false), [(0, 0), (1, 0), (0, 1)]);
    }
}

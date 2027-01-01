use std::collections::BTreeMap;

use sf_maps::{Node, Part, Tree, UnityRandom};

use crate::level::Level;
use crate::scripts::execution_order;
use crate::{Stage, is_active, is_under};

const DRAWS_OF_A_SNAKE: usize = 3;

#[derive(Clone, Copy)]
enum AtBirth {
    Between([f32; 2]),
    Snake,
}

struct Draw<T> {
    node: usize,
    place: usize,
    drawn: T,
}

/// The engine wakes every script of a map before it starts the first one, so their draws come in the order of the file.
/// What is copied wakes from the last object to the first, and the scripts of one object from the first to the last. A
/// script with an execution order of its own wakes in that order, before or after all others.
fn in_the_order_of_waking<T>(
    nodes: &[Node],
    wakes: impl Fn(usize) -> bool,
    is_a_scene: bool,
    draws: impl Fn(&Part) -> Option<T>,
) -> Vec<Draw<T>> {
    let mut parts: Vec<((i32, i64), Draw<T>)> = Vec::new();
    for (node, own) in nodes.iter().enumerate().filter(|(node, _)| wakes(*node)) {
        let mut first_of_the_object = None;
        for (place, part) in own.parts.iter().enumerate() {
            let Some(own_draw) = draws(part) else { continue };
            let file_order = own.file_orders.get(place).copied().unwrap_or_default();
            let first = *first_of_the_object.get_or_insert(file_order);
            let turn = (execution_order(part), if is_a_scene { file_order } else { -first });
            parts.push((turn, Draw { node, place, drawn: own_draw }));
        }
    }
    parts.sort_by_key(|(turn, _)| *turn);
    parts.into_iter().map(|(_, draw)| draw).collect()
}

fn draws_of(tree: &Tree) -> impl Iterator<Item = AtBirth> {
    let wakes = |node| is_active(&tree.nodes, node);
    in_the_order_of_waking(&tree.nodes, wakes, false, draws_when_it_awakes).into_iter().map(|draw| draw.drawn)
}

pub fn draws_of_a_copy(tree: &Tree) -> Vec<[f32; 2]> {
    let between = |draw| if let AtBirth::Between(between) = draw { Some(between) } else { None };
    draws_of(tree).filter_map(between).collect()
}

pub fn count_the_draws_of_a_copy(tree: &Tree) -> usize {
    draws_of(tree).map(|draw| if matches!(draw, AtBirth::Snake) { DRAWS_OF_A_SNAKE } else { 1 }).sum()
}

impl Level {
    pub fn awake(&mut self, stage: &mut Stage) {
        for root in self.roots() {
            self.draw_for_those_who_awake(stage, root);
        }
    }

    pub(crate) fn draw_for_those_who_awake(&mut self, stage: &mut Stage, under: usize) {
        for Draw { node, place, drawn } in self.of_those_who_wake(under, draws_when_it_awakes) {
            match drawn {
                AtBirth::Between(between) if !self.drawn_when_awake.contains_key(&(node, place)) => {
                    let drawn = self.luck.draw(&mut stage.random, node, between);
                    self.drawn_when_awake.insert((node, place), drawn);
                }
                AtBirth::Snake if self.snake_draws_from.is_none() && !self.luck.is_told() => {
                    self.snake_draws_from = Some(stage.random.clone());
                    stage.random.skip(DRAWS_OF_A_SNAKE);
                }
                _ => {}
            }
        }
    }

    /// The scripts are made in the order of the tree, but the engine starts them in the order in which they update.
    pub(crate) fn set_the_draws_of_the_start_aside(&self, stage: &mut Stage, under: usize) -> SetAside {
        if self.luck.is_told() {
            return SetAside::default();
        }
        let set_aside = self.of_those_who_wake(under, draws_when_it_starts).into_iter().map(|draw| {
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

fn draws_when_it_starts(part: &Part) -> Option<usize> {
    match part {
        Part::ObjectSpawner { .. } => Some(1),
        Part::PlayRandomClip { clips, enabled: true } => Some(usize::from(*clips != 0)),
        Part::RandomMaterial { possible_materials } => Some(usize::from(*possible_materials != 0)),
        Part::RandomObjects { .. } => Some(3),
        Part::RandomVariation { .. } => Some(4),
        _ => None,
    }
}

fn draws_when_it_awakes(part: &Part) -> Option<AtBirth> {
    match part {
        Part::CodeAnimation(own) => Some(AtBirth::Between([0.0, own.random_duration])),
        Part::RandomValue { min, max } | Part::RandomPitch { min, max } => Some(AtBirth::Between([*min, *max])),
        Part::RandomSize { between, .. } => Some(AtBirth::Between(*between)),
        Part::Snake(_) => Some(AtBirth::Snake),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use sf_maps::{Node, Part};

    use super::{Draw, draws_when_it_awakes, in_the_order_of_waking};

    #[test]
    fn a_map_wakes_in_the_order_of_its_file_and_a_copy_from_the_last_object_to_the_first() {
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
        assert_eq!(order(false), [(0, 0), (0, 1), (1, 0)]);
    }

    #[test]
    fn a_random_value_wakes_before_all_others() {
        let parts = vec![Part::RandomPitch { min: 0.0, max: 1.0 }, Part::RandomValue { min: 0.0, max: 1.0 }];
        let file_orders = vec![10, 20];
        let (rotation, scale) = ([0.0, 0.0, 0.0, 1.0], [1.0; 3]);
        let (name, parent, active, layer, position) = ("Barrel".into(), None, true, 0, [0.0; 3]);
        let barrel = Node { name, parent, active, layer, position, rotation, scale, parts, file_orders };
        for is_a_scene in [true, false] {
            let draws =
                in_the_order_of_waking(std::slice::from_ref(&barrel), |_| true, is_a_scene, draws_when_it_awakes);
            assert_eq!(draws.into_iter().map(|draw| draw.place).collect::<Vec<_>>(), [1, 0]);
        }
    }
}

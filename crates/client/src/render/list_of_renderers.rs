use std::collections::hash_map::Entry;
use std::collections::{HashMap, HashSet};

use sf_maps::draw::{Node, Scene};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Part {
    Own(usize),
    Copy(usize),
}

#[derive(Debug, Default)]
struct Tied {
    node: usize,
    in_file: Vec<usize>,
    children_first: Vec<usize>,
    has_a_copy: bool,
}

/// At equal depth the engine draws in the order of this list. An object that is switched on or off goes through its
/// children first.
#[derive(Debug, Default)]
pub struct ListOfRenderers {
    parts: Vec<Option<Part>>,
    places: HashMap<Part, usize>,
    children_first: Vec<usize>,
    tied: Vec<Tied>,
}

fn children_first(nodes: &[Node]) -> Vec<usize> {
    let mut children = vec![vec![]; nodes.len()];
    let mut left = vec![];
    for (node, own) in nodes.iter().enumerate() {
        own.parent.map_or(&mut left, |parent| &mut children[parent]).push(node);
    }
    let mut parents_first = Vec::with_capacity(nodes.len());
    while let Some(node) = left.pop() {
        parents_first.push(node);
        left.append(&mut children[node]);
    }
    parents_first.reverse();
    parents_first
}

impl ListOfRenderers {
    pub fn of(scene: &Scene, shown: &[bool]) -> Self {
        let [listed, hangs] =
            [&scene.listed, &scene.tied].map(|nodes| nodes.iter().copied().collect::<HashSet<usize>>());
        let children_first: Vec<_> =
            children_first(&scene.nodes).into_iter().filter(|node| listed.contains(node)).collect();
        let tied_above = |node: usize| {
            let above = std::iter::successors(Some(node), |node| scene.nodes[*node].parent);
            above.filter(|node| hangs.contains(node)).last()
        };
        let mut tied: Vec<Tied> = scene.tied.iter().map(|node| Tied { node: *node, ..Tied::default() }).collect();
        let places: HashMap<usize, usize> = scene.tied.iter().enumerate().map(|(place, node)| (*node, place)).collect();
        for node in &children_first {
            if let Some(above) = tied_above(*node) {
                tied[places[&above]].children_first.push(*node);
            }
        }
        for node in &scene.listed {
            if let Some(above) = tied_above(*node) {
                tied[places[&above]].in_file.push(*node);
            }
        }
        let mut own = Self { children_first, tied, ..Self::default() };
        scene.listed.iter().filter(|node| shown[**node]).for_each(|node| own.add(Part::Own(*node)));
        own
    }

    pub fn place(&self, node: usize) -> i32 {
        let place = self.places.get(&Part::Copy(node)).or_else(|| self.places.get(&Part::Own(node)));
        place.map_or(i32::MAX, |place| *place as i32)
    }

    fn add(&mut self, part: Part) {
        if let Entry::Vacant(place) = self.places.entry(part) {
            place.insert(self.parts.len());
            self.parts.push(Some(part));
        }
    }

    fn take_out_and_fill_the_gap(&mut self, part: Part) {
        let Some(gap) = self.places.remove(&part) else { return };
        self.parts[gap] = None;
        while self.parts.pop_if(|last| last.is_none()).is_some() {}
        if gap < self.parts.len()
            && let Some(last) = self.parts.pop().flatten()
        {
            self.parts[gap] = Some(last);
            self.places.insert(last, gap);
        }
    }

    /// What a fight drops stands behind the map in the engine's list, and that fills the gap.
    fn take_out(&mut self, part: Part) {
        if let Some(gap) = self.places.remove(&part) {
            self.parts[gap] = None;
        }
        if self.places.is_empty() {
            self.parts.clear();
        }
    }

    pub fn switch(&mut self, before: &[bool], now: &[bool]) {
        let nodes = std::mem::take(&mut self.children_first);
        for node in nodes.iter().filter(|node| before[**node] && !now[**node]) {
            self.take_out(Part::Own(*node));
            self.take_out(Part::Copy(*node));
        }
        for node in nodes.iter().filter(|node| !before[**node] && now[**node]) {
            self.add(Part::Own(*node));
        }
        self.children_first = nodes;
    }

    /// While a map slides, the game puts a copy in the place of each part that hangs on a joint.
    pub fn put_copies_in_place_of(&mut self, stand_ins: &HashSet<usize>, shown: &[bool]) -> bool {
        let mut tied = std::mem::take(&mut self.tied);
        let is_shown = |node: &&usize| shown[**node];
        let comes = |own: &Tied| !own.has_a_copy && stand_ins.contains(&own.node);
        let goes = |own: &Tied| own.has_a_copy && !stand_ins.contains(&own.node);
        let has_changed = tied.iter().any(|own| comes(own) || goes(own));
        for own in tied.iter().filter(|own| comes(own)) {
            own.in_file.iter().filter(is_shown).for_each(|node| self.add(Part::Copy(*node)));
            own.children_first.iter().for_each(|node| self.take_out_and_fill_the_gap(Part::Own(*node)));
        }
        for own in tied.iter().filter(|own| goes(own)) {
            own.children_first.iter().filter(is_shown).for_each(|node| self.add(Part::Own(*node)));
        }
        for own in tied.iter().filter(|own| goes(own)).rev() {
            own.children_first.iter().for_each(|node| self.take_out_and_fill_the_gap(Part::Copy(*node)));
        }
        for own in &mut tied {
            own.has_a_copy = stand_ins.contains(&own.node);
        }
        self.tied = tied;
        has_changed
    }
}

#[cfg(test)]
mod tests {
    use sf_maps::draw::{Node, Scene};

    use super::ListOfRenderers;

    const ROOT: usize = 0;
    const PLATFORM: usize = 1;
    const MOSS: usize = 2;
    const BALL: usize = 3;
    const SPIKES: [usize; 2] = [4, 5];
    const GROUND: usize = 6;

    fn map() -> Scene {
        let parents = [None, Some(ROOT), Some(PLATFORM), Some(ROOT), Some(BALL), Some(BALL), Some(ROOT)];
        let node = |parent| Node {
            name: String::new(),
            parent,
            active: true,
            position: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            scripts: vec![],
            layer: 0,
            mass: None,
        };
        let listed = vec![SPIKES[1], SPIKES[0], BALL, PLATFORM, MOSS, GROUND];
        Scene { nodes: parents.map(node).into(), listed, tied: vec![BALL], ..Scene::default() }
    }

    fn order(list: &ListOfRenderers) -> Vec<usize> {
        let mut nodes: Vec<usize> = (0..=GROUND).filter(|node| list.place(*node) < i32::MAX).collect();
        nodes.sort_by_key(|node| list.place(*node));
        nodes
    }

    #[test]
    fn a_map_that_comes_on_keeps_the_list_as_the_engine_does() {
        let (on, off) = ([true; 7], [false; 7]);
        let map = map();
        let mut list = ListOfRenderers::of(&map, &on);
        assert_eq!(order(&list), map.listed);
        list.switch(&on, &off);
        assert_eq!(order(&list), [0; 0]);
        list.switch(&off, &on);
        assert_eq!(order(&list), [MOSS, PLATFORM, SPIKES[0], SPIKES[1], BALL, GROUND]);
        assert!(list.put_copies_in_place_of(&[BALL, SPIKES[0], SPIKES[1]].into(), &on));
        assert_eq!(order(&list), [MOSS, PLATFORM, BALL, SPIKES[0], SPIKES[1], GROUND]);
        assert!(list.put_copies_in_place_of(&[].into(), &on));
        assert_eq!(order(&list), [MOSS, PLATFORM, SPIKES[0], BALL, SPIKES[1], GROUND]);
    }

    #[test]
    fn what_is_switched_on_in_a_fight_comes_last() {
        let (on, mut without_the_moss) = ([true; 7], [true; 7]);
        without_the_moss[MOSS] = false;
        let mut list = ListOfRenderers::of(&map(), &on);
        list.switch(&on, &without_the_moss);
        assert_eq!(order(&list), [SPIKES[1], SPIKES[0], BALL, PLATFORM, GROUND]);
        list.switch(&without_the_moss, &on);
        assert_eq!(order(&list), [SPIKES[1], SPIKES[0], BALL, PLATFORM, GROUND, MOSS]);
    }
}

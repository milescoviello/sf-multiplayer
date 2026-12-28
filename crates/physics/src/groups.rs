use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::population::JointId;
use crate::rounds::Bodies;

const UNPLACED: usize = usize::MAX;
const GONE: usize = usize::MAX - 1;

#[derive(Clone, Debug, Default)]
pub struct Ids {
    freed: Vec<usize>,
    next: usize,
}

impl Ids {
    pub fn take(&mut self) -> usize {
        self.freed.pop().unwrap_or_else(|| {
            self.next += 1;
            self.next - 1
        })
    }

    pub fn give_back(&mut self, id: usize) {
        self.freed.push(id);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Hold {
    Touch((usize, usize)),
    Joint(JointId),
}

#[derive(Clone, Copy, Debug)]
pub struct Link {
    pub hold: Hold,
    pub bodies: Bodies,
    pub is_to_a_held_body: bool,
}

#[derive(Clone, Debug, Default)]
struct Group {
    members: VecDeque<usize>,
    links: VecDeque<Link>,
}

/// Which contacts share a batch changes the last bits, and the batches follow the groups' ids and the order of their
/// members, so both are kept exactly as the engine does it.
#[derive(Clone, Debug, Default)]
pub struct Groups {
    ids: Ids,
    of_body: Vec<usize>,
    by_id: BTreeMap<usize, Group>,
}

impl Groups {
    pub fn add_body(&mut self, body: usize) {
        if self.of_body.len() <= body {
            self.of_body.resize(body + 1, GONE);
        }
        self.of_body[body] = UNPLACED;
    }

    pub fn remove_bodies(&mut self, bodies: &[usize]) {
        let mut empty = BTreeSet::new();
        for body in bodies {
            let id = std::mem::replace(&mut self.of_body[*body], GONE);
            let Some(group) = self.by_id.get_mut(&id) else { continue };
            group.members.retain(|member| member != body);
            if group.members.is_empty() {
                empty.insert(id);
            }
        }
        for id in empty {
            self.by_id.remove(&id);
            self.ids.give_back(id);
        }
    }

    pub fn connect(&mut self, new: &[Link]) {
        new.iter().flat_map(|link| link.bodies).flatten().for_each(|body| self.place(body));
        for link in new {
            let mut bodies = link.bodies.into_iter().flatten().map(|body| self.of_body[body]);
            let (Some(kept), other) = (bodies.next(), bodies.next()) else { continue };
            let gone = other.filter(|other| *other != kept).and_then(|other| Some((other, self.by_id.remove(&other)?)));
            let Some(group) = self.by_id.get_mut(&kept) else { continue };
            group.links.push_front(*link);
            if let Some((id, gone)) = gone {
                gone.members.iter().for_each(|body| self.of_body[*body] = kept);
                group.members.extend(gone.members);
                group.links.extend(gone.links);
                self.ids.give_back(id);
            }
        }
        (0..self.of_body.len()).for_each(|body| self.place(body));
    }

    fn place(&mut self, body: usize) {
        if self.of_body[body] == UNPLACED {
            self.of_body[body] = self.ids.take();
            self.by_id.insert(self.of_body[body], Group { members: [body].into(), links: VecDeque::new() });
        }
    }

    pub fn of(&self, body: usize) -> Option<usize> {
        Some(self.of_body[body]).filter(|group| *group != GONE && *group != UNPLACED)
    }

    pub fn touches(&self) -> impl Iterator<Item = (usize, (usize, usize))> {
        self.by_id.values().flat_map(|group| group.links.iter().enumerate()).filter_map(|(turn, link)| {
            match link.hold {
                Hold::Touch(key) => Some((turn, key)),
                Hold::Joint(_) => None,
            }
        })
    }

    /// The engine hands groups to its threads in packs, and four constraints solved at once always share a pack.
    pub fn packed(&self, awake: &[usize], constrained: &BTreeSet<usize>) -> Vec<Vec<usize>> {
        const FULL_FROM: usize = 32;
        let mut packs = vec![vec![]];
        let (mut bodies, mut has_constraints) = (0, false);
        for group in awake {
            if bodies >= FULL_FROM && has_constraints {
                packs.push(vec![]);
                (bodies, has_constraints) = (0, false);
            }
            bodies += self.by_id[group].members.len();
            has_constraints |= constrained.contains(group);
            if let Some(pack) = packs.last_mut() {
                pack.push(*group);
            }
        }
        packs
    }

    pub fn turns(&self) -> Vec<(Reverse<usize>, usize)> {
        let mut turns = vec![(Reverse(0), 0); self.of_body.len()];
        for (id, group) in &self.by_id {
            let from_the_back = group.members.iter().rev().enumerate();
            from_the_back.for_each(|(place, body)| turns[*body] = (Reverse(*id), place));
        }
        turns
    }

    pub fn drop_links(&mut self, lost: &[Hold]) -> Vec<usize> {
        let mut changed = Vec::new();
        for group in self.by_id.values_mut() {
            let links = group.links.len();
            group.links.retain(|link| !lost.contains(&link.hold));
            if group.links.len() < links {
                changed.extend(&group.members);
            }
        }
        changed
    }

    pub fn lean_on_held_bodies(&self) -> impl Iterator<Item = usize> {
        let leans = |group: &&Group| group.links.iter().any(|link| link.is_to_a_held_body);
        self.by_id.values().filter(leans).filter_map(|group| group.members.front().copied())
    }

    pub fn build_again_around(&mut self, bodies: &[usize]) {
        let changed: BTreeSet<usize> = bodies.iter().filter_map(|body| self.of(*body)).collect();
        for id in changed {
            self.build_again(id);
        }
    }

    /// A group that loses a link starts from nothing: each body takes an id of its own, and what still holds joins them.
    /// The group with the shorter chain of ids goes into the other, and both lists come out the other way round.
    fn build_again(&mut self, id: usize) {
        let Some(Group { members, links }) = self.by_id.remove(&id) else { return };
        self.ids.give_back(id);
        for body in &members {
            self.of_body[*body] = self.ids.take();
        }
        let own: Vec<usize> = members.iter().map(|body| self.of_body[*body]).collect();
        let mut joined_to: BTreeMap<usize, usize> = BTreeMap::new();
        let top = |joined_to: &BTreeMap<usize, usize>, id: usize| {
            let chain = std::iter::successors(Some(id), |id| joined_to.get(id).copied());
            chain.fold((id, 0), |(_, length), id| (id, length + 1))
        };
        for link in &links {
            let [Some(a), Some(b)] = link.bodies.map(|body| body.map(|body| top(&joined_to, self.of_body[body])))
            else {
                continue;
            };
            if a.0 != b.0 {
                let (short, long) = if a.1 < b.1 { (a, b) } else { (b, a) };
                joined_to.insert(short.0, long.0);
            }
        }
        for (body, id) in members.iter().zip(&own) {
            let id = top(&joined_to, *id).0;
            self.of_body[*body] = id;
            self.by_id.entry(id).or_default().members.push_front(*body);
        }
        own.into_iter().filter(|id| !self.by_id.contains_key(id)).for_each(|id| self.ids.give_back(id));
        for link in links {
            let group =
                link.bodies.into_iter().flatten().next().and_then(|body| self.by_id.get_mut(&self.of_body[body]));
            if let Some(group) = group {
                group.links.push_front(link);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Groups, Hold, Link};

    fn touching(met: &[[usize; 2]]) -> Vec<Link> {
        met.iter()
            .map(|[a, b]| Link { hold: Hold::Touch((*a, *b)), bodies: [Some(*a), Some(*b)], is_to_a_held_body: false })
            .collect()
    }

    fn groups(bodies: usize, met: &[[usize; 2]]) -> Groups {
        let mut groups = Groups::default();
        (0..bodies).for_each(|body| groups.add_body(body));
        groups.connect(&touching(met));
        groups
    }

    fn part(groups: &mut Groups, lost: Hold) {
        let changed = groups.drop_links(&[lost]);
        groups.build_again_around(&changed);
    }

    #[test]
    fn a_group_keeps_the_first_bodys_id_and_the_last_freed_id_comes_back_first() {
        let mut groups = groups(4, &[[0, 1], [2, 3]]);
        assert_eq!(groups.of_body, [0, 0, 2, 2]);
        part(&mut groups, Hold::Touch((0, 1)));
        assert_eq!(groups.of_body, [0, 3, 2, 2]);
        part(&mut groups, Hold::Touch((2, 3)));
        assert_eq!(groups.of_body, [0, 3, 2, 1]);
    }

    #[test]
    fn a_chain_only_splits_where_nothing_else_holds_it() {
        let mut groups = groups(3, &[[0, 1], [1, 2], [0, 2]]);
        part(&mut groups, Hold::Touch((0, 2)));
        assert_eq!(groups.of_body, [0, 0, 0]);
        part(&mut groups, Hold::Touch((0, 1)));
        assert_eq!(groups.of_body, [2, 1, 1]);
    }

    #[test]
    fn the_shorter_chain_of_ids_goes_into_the_longer_one() {
        let mut groups = groups(3, &[[0, 2], [1, 2], [0, 1]]);
        part(&mut groups, Hold::Touch((0, 1)));
        assert_eq!(groups.of_body, [2, 2, 2]);
    }

    #[test]
    fn a_group_that_joins_comes_last_and_a_lost_contact_turns_both_lists_round() {
        let mut groups = groups(4, &[[0, 1], [2, 3], [1, 2]]);
        let ground = Link { hold: Hold::Touch((3, 9)), bodies: [Some(3), None], is_to_a_held_body: false };
        groups.connect(&[ground]);
        let order = |groups: &Groups| groups.touches().map(|(_, key)| key).collect::<Vec<_>>();
        assert_eq!(groups.by_id[&0].members, [0, 1, 2, 3]);
        assert_eq!(order(&groups), [(3, 9), (1, 2), (0, 1), (2, 3)]);
        part(&mut groups, ground.hold);
        assert_eq!(groups.by_id[&0].members, [3, 2, 1, 0]);
        assert_eq!(order(&groups), [(2, 3), (0, 1), (1, 2)]);
    }

    #[test]
    fn the_ids_of_removed_bodies_are_free_before_new_links_are_made() {
        let mut groups = groups(3, &[]);
        groups.remove_bodies(&[1]);
        groups.add_body(3);
        groups.connect(&touching(&[[2, 3]]));
        assert_eq!((groups.of_body[2], groups.of(1), groups.by_id.len()), (2, None, 2));
        groups.add_body(4);
        groups.connect(&[]);
        assert_eq!(groups.of(4), Some(1));
    }
}

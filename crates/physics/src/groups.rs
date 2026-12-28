use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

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
}

#[derive(Clone, Debug, Default)]
struct Group {
    members: Vec<usize>,
    links: Vec<Link>,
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

    pub fn remove_body(&mut self, body: usize) {
        let id = std::mem::replace(&mut self.of_body[body], GONE);
        let Some(group) = self.by_id.get_mut(&id) else { return };
        group.members.retain(|member| *member != body);
        if group.members.is_empty() {
            self.by_id.remove(&id);
            self.ids.give_back(id);
        }
    }

    pub fn connect(&mut self, new: &[Link]) {
        new.iter().flat_map(|link| link.bodies).flatten().for_each(|body| self.place(body));
        for link in new {
            if let [Some(a), Some(b)] = link.bodies {
                self.join(a, b);
            }
            if let Some(group) = self.group_of(link) {
                group.links.insert(0, *link);
            }
        }
        (0..self.of_body.len()).for_each(|body| self.place(body));
    }

    fn place(&mut self, body: usize) {
        if self.of_body[body] == UNPLACED {
            self.of_body[body] = self.ids.take();
            self.by_id.insert(self.of_body[body], Group { members: vec![body], links: vec![] });
        }
    }

    fn join(&mut self, first: usize, second: usize) {
        let (kept, gone) = (self.of_body[first], self.of_body[second]);
        if kept == gone {
            return;
        }
        let mut group = self.by_id.remove(&gone).unwrap_or_default();
        for body in &group.members {
            self.of_body[*body] = kept;
        }
        let mut older = self.by_id.remove(&kept).unwrap_or_default();
        group.members.append(&mut older.members);
        group.links.append(&mut older.links);
        self.by_id.insert(kept, group);
        self.ids.give_back(gone);
    }

    fn group_of(&mut self, link: &Link) -> Option<&mut Group> {
        let body = link.bodies.into_iter().flatten().next()?;
        self.by_id.get_mut(&self.of_body[body])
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
            group.members.iter().enumerate().for_each(|(place, body)| turns[*body] = (Reverse(*id), place));
        }
        turns
    }

    /// A group that loses a link turns both its lists round. Even one that stays whole takes a new id, and which one is
    /// only right for most piles (#147).
    pub fn part(&mut self, lost: &[Hold]) {
        let mut changed = BTreeSet::new();
        let mut parted = Vec::new();
        for hold in lost {
            for (id, group) in &mut self.by_id {
                if let Some(at) = group.links.iter().position(|link| link.hold == *hold) {
                    parted.extend(both(&group.links.remove(at)));
                    changed.insert(*id);
                }
            }
        }
        let mut left = Vec::new();
        for (_, group) in self.by_id.iter_mut().filter(|(id, _)| changed.contains(id)) {
            group.links.reverse();
            group.members.reverse();
            left.extend(group.links.iter().filter_map(both));
        }
        for (index, bodies) in parted.iter().enumerate() {
            self.split(*bodies, &[&left[..], &parted[index + 1..]].concat());
        }
    }

    fn split(&mut self, [a, b]: [usize; 2], links: &[[usize; 2]]) {
        let (older, newer) = (a.min(b), a.max(b));
        let old = self.of_body[older];
        if old != self.of_body[newer] {
            return;
        }
        let leaving = self.linked_to(newer, links);
        let first = self.by_id[&old].members.iter().find(|body| [older, newer].contains(body));
        if leaving[older] && first == Some(&newer) {
            return;
        }
        let id = self.ids.take();
        let Group { members, links } = self.by_id.remove(&old).unwrap_or_default();
        let (moved, kept): (Vec<usize>, Vec<usize>) = members.into_iter().partition(|body| leaving[*body]);
        let leaves = |link: &Link| link.bodies.iter().flatten().any(|body| leaving[*body]);
        let (moved_links, kept_links): (Vec<Link>, Vec<Link>) = links.into_iter().partition(leaves);
        for body in &moved {
            self.of_body[*body] = id;
        }
        self.by_id.insert(id, Group { members: moved, links: moved_links });
        if kept.is_empty() {
            self.ids.give_back(old);
        } else {
            self.by_id.insert(old, Group { members: kept, links: kept_links });
        }
    }

    fn linked_to(&self, start: usize, links: &[[usize; 2]]) -> Vec<bool> {
        let mut found = vec![false; self.of_body.len()];
        found[start] = true;
        let mut open = vec![start];
        while let Some(body) = open.pop() {
            for other in links.iter().filter(|bodies| bodies.contains(&body)).flatten() {
                if !found[*other] {
                    found[*other] = true;
                    open.push(*other);
                }
            }
        }
        found
    }
}

fn both(link: &Link) -> Option<[usize; 2]> {
    if let [Some(a), Some(b)] = link.bodies { Some([a, b]) } else { None }
}

#[cfg(test)]
mod tests {
    use super::{Groups, Hold, Link};

    fn touching(met: &[[usize; 2]]) -> Vec<Link> {
        met.iter().map(|[a, b]| Link { hold: Hold::Touch((*a, *b)), bodies: [Some(*a), Some(*b)] }).collect()
    }

    fn groups(bodies: usize, met: &[[usize; 2]]) -> Groups {
        let mut groups = Groups::default();
        (0..bodies).for_each(|body| groups.add_body(body));
        groups.connect(&touching(met));
        groups
    }

    fn part(groups: &mut Groups, lost: [usize; 2]) {
        groups.part(&[Hold::Touch((lost[0], lost[1]))]);
    }

    #[test]
    fn a_group_keeps_the_older_bodys_id_and_the_last_freed_id_comes_back_first() {
        let mut groups = groups(4, &[[0, 1], [2, 3]]);
        assert_eq!(groups.of_body, [0, 0, 2, 2]);
        part(&mut groups, [0, 1]);
        assert_eq!(groups.of_body, [0, 3, 2, 2]);
        part(&mut groups, [2, 3]);
        assert_eq!(groups.of_body, [0, 3, 2, 1]);
    }

    #[test]
    fn a_chain_only_splits_where_nothing_else_holds_it() {
        let mut groups = groups(3, &[[0, 1], [1, 2], [0, 2]]);
        part(&mut groups, [0, 2]);
        assert_eq!(groups.of_body, [2, 2, 2]);
        part(&mut groups, [0, 1]);
        assert_eq!(groups.of_body, [2, 0, 0]);
    }

    #[test]
    fn a_group_that_stays_whole_keeps_its_id_when_the_newer_body_stands_first() {
        let mut groups = groups(3, &[[0, 1], [1, 2], [0, 2]]);
        part(&mut groups, [0, 1]);
        assert_eq!((&groups.of_body, &groups.by_id[&2].members), (&vec![2, 2, 2], &vec![0, 1, 2]));
        let ground = Link { hold: Hold::Touch((2, 9)), bodies: [Some(2), None] };
        groups.connect(&[ground]);
        groups.part(&[ground.hold]);
        assert_eq!((&groups.of_body, &groups.by_id[&2].members), (&vec![2, 2, 2], &vec![2, 1, 0]));
    }

    #[test]
    fn the_newest_goes_first_and_a_lost_contact_turns_both_lists_round() {
        let mut groups = groups(4, &[[0, 1], [2, 3], [1, 2]]);
        let ground = Link { hold: Hold::Touch((3, 9)), bodies: [Some(3), None] };
        groups.connect(&[ground]);
        let order = |groups: &Groups| groups.touches().map(|(_, key)| key).collect::<Vec<_>>();
        assert_eq!(groups.by_id[&0].members, [3, 2, 1, 0]);
        assert_eq!(order(&groups), [(3, 9), (1, 2), (2, 3), (0, 1)]);
        groups.part(&[ground.hold]);
        assert_eq!(groups.by_id[&0].members, [0, 1, 2, 3]);
        assert_eq!(order(&groups), [(0, 1), (2, 3), (1, 2)]);
    }
}

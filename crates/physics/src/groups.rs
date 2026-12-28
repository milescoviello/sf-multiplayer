use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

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

/// Which contacts share a batch changes the last bits, and the batches follow the groups' ids and the order of their
/// members, so both are kept exactly as the engine does it.
#[derive(Clone, Debug, Default)]
pub struct Groups {
    ids: Ids,
    of_body: Vec<usize>,
    members: BTreeMap<usize, Vec<usize>>,
}

impl Groups {
    pub fn add_body(&mut self, body: usize) {
        if self.of_body.len() <= body {
            self.of_body.resize(body + 1, GONE);
        }
        self.of_body[body] = UNPLACED;
    }

    pub fn remove_body(&mut self, body: usize) {
        let group = std::mem::replace(&mut self.of_body[body], GONE);
        let Some(members) = self.members.get_mut(&group) else { return };
        members.retain(|member| *member != body);
        if members.is_empty() {
            self.members.remove(&group);
            self.ids.give_back(group);
        }
    }

    pub fn connect(&mut self, met: &[[Option<usize>; 2]]) {
        met.iter().flatten().flatten().for_each(|body| self.place(*body));
        for bodies in met {
            if let [Some(a), Some(b)] = *bodies {
                self.join(a, b);
            }
        }
        (0..self.of_body.len()).for_each(|body| self.place(body));
    }

    fn place(&mut self, body: usize) {
        if self.of_body[body] == UNPLACED {
            self.of_body[body] = self.ids.take();
            self.members.insert(self.of_body[body], vec![body]);
        }
    }

    fn join(&mut self, first: usize, second: usize) {
        let (kept, gone) = (self.of_body[first], self.of_body[second]);
        if kept == gone {
            return;
        }
        let mut members = self.members.remove(&gone).unwrap_or_default();
        members.append(&mut self.members.remove(&kept).unwrap_or_default());
        for body in &members {
            self.of_body[*body] = kept;
        }
        self.members.insert(kept, members);
        self.ids.give_back(gone);
    }

    pub fn of(&self, body: usize) -> Option<usize> {
        Some(self.of_body[body]).filter(|group| *group != GONE && *group != UNPLACED)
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
            bodies += self.members[group].len();
            has_constraints |= constrained.contains(group);
            if let Some(pack) = packs.last_mut() {
                pack.push(*group);
            }
        }
        packs
    }

    pub fn turns(&self) -> Vec<(Reverse<usize>, usize)> {
        let mut turns = vec![(Reverse(0), 0); self.of_body.len()];
        for (group, members) in &self.members {
            members.iter().enumerate().for_each(|(place, body)| turns[*body] = (Reverse(*group), place));
        }
        turns
    }

    /// Even a group that stays whole takes a new id. Which one is only right for most piles (#147).
    pub fn part(&mut self, parted: &[[usize; 2]], off_the_ground: &[usize], links: &[[usize; 2]]) {
        let losers = parted.iter().map(|bodies| bodies[0]).chain(off_the_ground.iter().copied());
        let hit: BTreeSet<usize> = losers.map(|body| self.of_body[body]).collect();
        for group in hit {
            self.members.entry(group).or_default().reverse();
        }
        for (index, [a, b]) in parted.iter().enumerate() {
            let still_linked = [links, &parted[index + 1..]].concat();
            self.split(*a.min(b), *a.max(b), &still_linked);
        }
    }

    fn split(&mut self, older: usize, newer: usize, links: &[[usize; 2]]) {
        let old = self.of_body[older];
        if old != self.of_body[newer] {
            return;
        }
        let leaving = self.linked_to(newer, links);
        let first = self.members[&old].iter().find(|body| [older, newer].contains(body));
        if leaving[older] && first == Some(&newer) {
            return;
        }
        let id = self.ids.take();
        let members = self.members.remove(&old).unwrap_or_default();
        let (moved, kept): (Vec<usize>, Vec<usize>) = members.into_iter().partition(|body| leaving[*body]);
        for body in &moved {
            self.of_body[*body] = id;
        }
        self.members.insert(id, moved);
        if kept.is_empty() {
            self.ids.give_back(old);
        } else {
            self.members.insert(old, kept);
        }
    }

    fn linked_to(&self, start: usize, links: &[[usize; 2]]) -> Vec<bool> {
        let mut found = vec![false; self.of_body.len()];
        found[start] = true;
        let mut open = vec![start];
        while let Some(body) = open.pop() {
            for other in links.iter().filter_map(|[a, b]| match body {
                _ if *a == body => Some(*b),
                _ if *b == body => Some(*a),
                _ => None,
            }) {
                if !found[other] {
                    found[other] = true;
                    open.push(other);
                }
            }
        }
        found
    }
}

#[cfg(test)]
mod tests {
    use super::Groups;

    fn groups(bodies: usize, met: &[[usize; 2]]) -> Groups {
        let mut groups = Groups::default();
        (0..bodies).for_each(|body| groups.add_body(body));
        groups.connect(&met.iter().map(|bodies| bodies.map(Some)).collect::<Vec<_>>());
        groups
    }

    #[test]
    fn a_group_keeps_the_older_bodys_id_and_the_last_freed_id_comes_back_first() {
        let mut groups = groups(4, &[[0, 1], [2, 3]]);
        assert_eq!(groups.of_body, [0, 0, 2, 2]);
        groups.part(&[[0, 1]], &[], &[[2, 3]]);
        assert_eq!(groups.of_body, [0, 3, 2, 2]);
        groups.part(&[[2, 3]], &[], &[]);
        assert_eq!(groups.of_body, [0, 3, 2, 1]);
    }

    #[test]
    fn a_chain_only_splits_where_nothing_else_holds_it() {
        let mut groups = groups(3, &[[0, 1], [1, 2]]);
        groups.part(&[[0, 2]], &[], &[[0, 1], [1, 2]]);
        assert_eq!(groups.of_body, [2, 2, 2]);
        groups.part(&[[0, 1]], &[], &[[1, 2]]);
        assert_eq!(groups.of_body, [2, 0, 0]);
    }

    #[test]
    fn a_group_that_stays_whole_keeps_its_id_when_the_newer_body_stands_first() {
        let ring = [[0, 1], [1, 2], [0, 2]];
        let mut groups = groups(3, &ring);
        groups.part(&ring[..1], &[], &ring[1..]);
        assert_eq!((&groups.of_body, &groups.members[&2]), (&vec![2, 2, 2], &vec![0, 1, 2]));
        groups.part(&ring[1..2], &[], &[ring[0], ring[2]]);
        assert_eq!((&groups.of_body, &groups.members[&2]), (&vec![2, 2, 2], &vec![2, 1, 0]));
    }

    #[test]
    fn a_group_that_leaves_the_ground_stays_whole_and_turns_round() {
        let mut groups = groups(3, &[[0, 1], [1, 2]]);
        let (before, links) = (groups.members[&0].clone(), [[0, 1], [1, 2]]);
        groups.part(&[], &[2, 0], &links);
        assert_eq!(groups.of_body, [0, 0, 0]);
        assert!(groups.members[&0].iter().eq(before.iter().rev()));
    }

    #[test]
    fn the_newer_group_goes_first_and_a_lost_contact_turns_the_order_around() {
        let mut groups = groups(4, &[[0, 1], [2, 3], [1, 2]]);
        assert_eq!(groups.members[&0], [3, 2, 1, 0]);
        groups.part(&[[1, 2]], &[], &[[0, 1], [2, 3], [0, 2]]);
        assert_eq!(groups.members[&2], [0, 1, 2, 3]);
    }
}

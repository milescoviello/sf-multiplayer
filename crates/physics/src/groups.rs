use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::population::JointId;
use crate::rounds::Bodies;

const UNPLACED: usize = usize::MAX;
const GONE: usize = usize::MAX - 1;
const PLACES_AT_FIRST: usize = 256;

#[derive(Clone, Debug, Default)]
pub struct Ids {
    freed: Vec<usize>,
    next: usize,
}

impl Ids {
    pub fn all_given_back(count: usize) -> Self {
        Self { freed: (0..count).collect(), next: count }
    }

    pub fn take(&mut self) -> usize {
        self.freed.pop().unwrap_or_else(|| {
            self.next += 1;
            self.next - 1
        })
    }

    pub fn give_back(&mut self, id: usize) {
        self.freed.push(id);
    }

    /// The engine does not keep the highest number it has given out as a free one, it counts back by one.
    pub fn give_back_or_count_back(&mut self, id: usize) {
        if id + 1 == self.next {
            self.next = id;
        } else {
            self.give_back(id);
        }
    }

    pub fn use_up_freed(&mut self, count: usize) {
        self.freed.truncate(self.freed.len().saturating_sub(count));
    }

    /// The engine hands these out before the ids that were free already.
    fn grow(&mut self, places: std::ops::Range<usize>) {
        self.freed.splice(0..0, (self.next..places.start).rev());
        self.next = places.end;
        self.freed.extend(places.rev());
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Hold {
    Touch((usize, usize)),
    Joint(JointId),
}

#[derive(Clone, Copy, Debug)]
pub struct Link {
    pub hold: Hold,
    pub bodies: Bodies,
    pub are_held: [bool; 2],
}

impl Link {
    pub fn is_to_a_held_body(&self) -> bool {
        self.are_held.contains(&true)
    }

    fn held(&self) -> impl Iterator<Item = usize> {
        self.bodies.into_iter().zip(self.are_held).filter_map(|(body, is_held)| body.filter(|_| is_held))
    }
}

#[derive(Clone, Debug, Default)]
struct Group {
    members: VecDeque<usize>,
    links: VecDeque<Link>,
}

#[derive(Clone, Copy)]
enum Place {
    Own(usize),
    StandIn(usize),
}

#[derive(Clone, Copy, Debug)]
struct End {
    id: usize,
    chain: usize,
}

/// The group with the shorter chain of ids goes into the other.
fn short_and_long(a: End, b: End) -> (End, End) {
    if a.chain < b.chain { (a, b) } else { (b, a) }
}

#[derive(Clone, Debug, Default)]
struct Joined {
    to: Vec<Option<usize>>,
}

impl Joined {
    fn end_of(&self, id: usize) -> End {
        let mut end = End { id, chain: 1 };
        while let Some(next) = self.to.get(end.id).copied().flatten() {
            end = End { id: next, chain: end.chain + 1 };
        }
        end
    }

    fn join(&mut self, short: usize, long: usize) {
        if self.to.len() <= short {
            self.to.resize(short + 1, None);
        }
        self.to[short] = Some(long);
    }

    fn join_all(&mut self, ends: &[[Option<usize>; 2]]) {
        for [a, b] in ends {
            let (Some(a), Some(b)) = (*a, *b) else { continue };
            let (short, long) = short_and_long(self.end_of(a), self.end_of(b));
            if short.id != long.id {
                self.join(short.id, long.id);
            }
        }
    }

    fn part(&mut self, ids: &[usize]) {
        for id in ids {
            if let Some(to) = self.to.get_mut(*id) {
                *to = None;
            }
        }
    }
}

/// Which contacts share a batch changes the last bits, and the batches follow the groups' ids and the order of their
/// members, so both are kept exactly as the engine does it.
#[derive(Clone, Debug)]
pub struct Groups {
    switched: Vec<(usize, bool)>,
    unplaced: Vec<usize>,
    unplaced_elsewhere: usize,
    held: BTreeSet<usize>,
    just_held: BTreeSet<usize>,
    stand_ins: Vec<usize>,
    stand_ins_of: BTreeMap<usize, (usize, Vec<usize>)>,
    ids: Ids,
    of_body: Vec<usize>,
    nodes: Ids,
    nodes_until: usize,
    node_of: Vec<usize>,
    passing_nodes: Vec<(usize, usize)>,
    by_id: BTreeMap<usize, Group>,
    listed_last: BTreeSet<usize>,
    fell_apart: BTreeSet<usize>,
    taken: usize,
    places: usize,
    ids_until: usize,
    joined: Joined,
}

impl Default for Groups {
    fn default() -> Self {
        Self {
            switched: vec![],
            unplaced: vec![],
            unplaced_elsewhere: 0,
            held: BTreeSet::new(),
            just_held: BTreeSet::new(),
            stand_ins: vec![],
            stand_ins_of: BTreeMap::new(),
            ids: Ids::default(),
            of_body: vec![],
            nodes: Ids::default(),
            nodes_until: PLACES_AT_FIRST,
            node_of: vec![],
            passing_nodes: vec![],
            by_id: BTreeMap::new(),
            listed_last: BTreeSet::new(),
            fell_apart: BTreeSet::new(),
            taken: 0,
            places: PLACES_AT_FIRST,
            ids_until: PLACES_AT_FIRST,
            joined: Joined::default(),
        }
    }
}

impl Groups {
    pub fn add_body(&mut self, body: usize) {
        if self.of_body.len() <= body {
            self.of_body.resize(body + 1, GONE);
            self.node_of.resize(body + 1, GONE);
        }
        self.node_of[body] = self.take_a_node();
        self.wait_for_a_place(body);
    }

    pub fn add_bodies_elsewhere(&mut self, count: usize) {
        for _ in 0..count {
            self.take_a_node();
        }
        self.unplaced_elsewhere += count;
    }

    pub fn add_bodies_elsewhere_behind(&mut self, gone: usize, count: usize) {
        let left: Vec<usize> = (0..gone).map(|_| self.take_a_node()).collect();
        self.add_bodies_elsewhere(count);
        self.taken -= gone;
        for node in left {
            self.nodes.give_back(node);
        }
    }

    pub fn take_a_passing_place(&mut self) -> usize {
        self.take_a_node()
    }

    pub fn leave_a_passing_place(&mut self, node: usize, bodies_gone_before: usize) {
        self.passing_nodes.push((bodies_gone_before, node));
    }

    fn take_a_node(&mut self) -> usize {
        self.taken += 1;
        while self.taken > self.places {
            self.places *= 2;
        }
        self.make_nodes();
        self.nodes.take()
    }

    fn make_nodes(&mut self) {
        if self.places > self.nodes_until {
            self.nodes.grow(self.nodes_until..self.places);
            self.nodes_until = self.places;
        }
    }

    /// Before the engine builds the groups it makes room for the stand-ins of held bodies. A body that leaves has its place
    /// until then.
    pub fn make_room(&mut self, held_bodies: usize, new: &[Link], lost: &[Hold]) {
        const ROUNDED_TO: usize = 32;
        self.switch();
        let old = self.by_id.values().flat_map(|group| &group.links).filter(|link| !lost.contains(&link.hold));
        let links = old.chain(new);
        let wanted = self.taken + held_bodies + links.map(|link| link.held().count()).sum::<usize>();
        if wanted > self.places {
            self.places = wanted.next_multiple_of(ROUNDED_TO);
            self.make_nodes();
        }
    }

    /// The ids of the new places come before all that were free, also those that were given back in this step.
    pub fn make_ids(&mut self) {
        if self.places > self.ids_until {
            self.ids.grow(self.ids_until..self.places);
            self.ids_until = self.places;
        }
    }

    fn wait_for_a_place(&mut self, body: usize) {
        self.of_body[body] = UNPLACED;
        self.unplaced.push(body);
    }

    pub fn remove_bodies(&mut self, bodies: &[usize]) {
        let passing = std::mem::take(&mut self.passing_nodes);
        self.taken -= bodies.len() + passing.len();
        let passing = passing.into_iter().map(|(before, node)| ((before, false), node));
        let own = bodies.iter().enumerate().map(|(turn, body)| ((turn, true), self.node_of[*body]));
        let mut leaving: Vec<((usize, bool), usize)> = passing.chain(own).collect();
        leaving.sort_by_key(|(turn, _)| *turn);
        for (_, node) in leaving {
            self.nodes.give_back(node);
        }
        let mut empty = BTreeSet::new();
        self.unplaced.retain(|body| !bodies.contains(body));
        for body in bodies {
            self.held.remove(body);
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
        self.switch();
        for _ in 0..std::mem::take(&mut self.unplaced_elsewhere) {
            self.ids.take();
        }
        self.held.extend(new.iter().flat_map(Link::held));
        for body in new.iter().flat_map(|link| link.bodies).flatten() {
            if self.of_body[body] == UNPLACED {
                self.place(body);
            }
        }
        for link in new {
            let mut bodies = link.bodies.into_iter().flatten().filter_map(|body| self.with_the_held(body));
            let (Some(kept), other) = (bodies.next(), bodies.next()) else { continue };
            let Some(group) = self.by_id.get_mut(&kept) else { continue };
            group.links.push_front(*link);
            if let Some(gone) = other {
                self.unite(kept, gone);
            }
        }
        for body in std::mem::take(&mut self.unplaced) {
            if self.of_body[body] == UNPLACED {
                self.place(body);
            }
        }
    }

    pub fn hold(&mut self, body: usize, on: bool) {
        self.switched.push((body, on));
    }

    /// Nothing is built again for a body that is held or let go: it keeps its place, its contacts and its joints.
    fn switch(&mut self) {
        for (body, on) in std::mem::take(&mut self.switched) {
            for link in self.by_id.values_mut().flat_map(|group| &mut group.links) {
                if let Some(end) = link.bodies.iter().position(|end| *end == Some(body)) {
                    link.are_held[end] = on;
                }
            }
            if on {
                self.held.insert(body);
                self.just_held.insert(body);
            } else {
                self.held.remove(&body);
                self.just_held.remove(&body);
            }
        }
    }

    fn unite(&mut self, kept: usize, gone: usize) {
        if kept == gone {
            return;
        }
        let Some(Group { members, links }) = self.by_id.remove(&gone) else { return };
        for body in &members {
            self.of_body[*body] = kept;
        }
        if let Some(group) = self.by_id.get_mut(&kept) {
            group.members.extend(members);
            group.links.extend(links);
        }
        self.ids.give_back(gone);
    }

    fn place(&mut self, body: usize) {
        self.of_body[body] = self.ids.take();
        self.by_id.insert(self.of_body[body], Group { members: [body].into(), ..Group::default() });
    }

    pub fn ids_until_now(&self) -> usize {
        self.ids.next
    }

    pub fn of(&self, body: usize) -> Option<usize> {
        self.with_the_held(body).filter(|_| !self.held.contains(&body))
    }

    fn with_the_held(&self, body: usize) -> Option<usize> {
        Some(self.of_body[body]).filter(|group| ![GONE, UNPLACED].contains(group))
    }

    pub fn touches(&self) -> impl Iterator<Item = (usize, (usize, usize))> {
        self.by_id.values().flat_map(|group| group.links.iter().enumerate()).filter_map(|(turn, link)| {
            match link.hold {
                Hold::Touch(key) => Some((turn, key)),
                Hold::Joint(_) => None,
            }
        })
    }

    /// The engine lists the groups that are awake before it looks at the touches that wake with them. A group with such a
    /// touch, and one that another wakes only then, is listed behind all others in that step. What is left of a group that
    /// falls apart in the same step is listed anew with the others.
    pub fn note_who_is_listed_last(&mut self, bodies: impl IntoIterator<Item = usize>) {
        self.listed_last = bodies.into_iter().filter_map(|body| self.of(body)).collect();
    }

    pub fn members_of_whole_groups_with(&self, is_wanted: impl Fn(&(usize, usize)) -> bool) -> Vec<usize> {
        let has_it =
            |group: &Group| group.links.iter().any(|link| matches!(&link.hold, Hold::Touch(key) if is_wanted(key)));
        let whole = self.by_id.iter().filter(|(id, group)| !self.fell_apart.contains(id) && has_it(group));
        whole.flat_map(|(_, group)| &group.members).copied().collect()
    }

    fn rank(&self, id: usize) -> (bool, usize) {
        (self.listed_last.contains(&id), id)
    }

    /// The engine hands groups to its threads in packs, and four constraints solved at once always share a pack.
    pub fn packed(&self, awake: &mut Vec<usize>, constrained: &mut [usize]) -> Vec<Vec<usize>> {
        const FULL_FROM: usize = 32;
        let mut packs = vec![vec![]];
        let (mut bodies, mut has_constraints) = (0, false);
        awake.sort_unstable_by_key(|group| self.rank(*group));
        awake.dedup();
        constrained.sort_unstable();
        for group in &*awake {
            if bodies >= FULL_FROM && has_constraints {
                packs.push(vec![]);
                (bodies, has_constraints) = (0, false);
            }
            bodies += self.free_members(*group).count();
            has_constraints |= constrained.binary_search(group).is_ok();
            if let Some(pack) = packs.last_mut() {
                pack.push(*group);
            }
        }
        packs
    }

    pub fn turns(&self) -> Vec<(Reverse<(bool, usize)>, usize)> {
        let mut turns = vec![(Reverse((false, 0)), 0); self.of_body.len()];
        for (id, group) in &self.by_id {
            let from_the_back = group.members.iter().rev().enumerate();
            from_the_back.for_each(|(place, body)| turns[*body] = (Reverse(self.rank(*id)), place));
        }
        turns
    }

    /// To the solver a held body is another one in each of its contacts, numbered as they come in the groups.
    pub fn turns_of_held_bodies(&self) -> BTreeMap<(usize, usize), usize> {
        let mut groups: Vec<(&usize, &Group)> = self.by_id.iter().collect();
        groups.sort_by_key(|(id, _)| self.rank(**id));
        let links = groups.into_iter().flat_map(|(_, group)| group.links.iter().rev());
        let held = links.filter(|link| link.is_to_a_held_body()).filter_map(|link| match link.hold {
            Hold::Touch(key) => Some(key),
            Hold::Joint(_) => None,
        });
        held.enumerate().map(|(turn, key)| (key, turn)).collect()
    }

    fn free_members(&self, id: usize) -> impl DoubleEndedIterator<Item = usize> {
        self.by_id[&id].members.iter().copied().filter(|body| !self.held.contains(body))
    }

    pub fn members_from_the_last(&self) -> impl Iterator<Item = usize> {
        self.by_id.keys().rev().flat_map(|id| self.free_members(*id).rev())
    }

    pub fn drop_links(&mut self, lost: &[Hold]) -> Vec<usize> {
        let mut changed = Vec::new();
        for group in self.by_id.values_mut() {
            let is_lost = |link: &Link| lost.contains(&link.hold);
            if group.links.iter().any(is_lost) {
                changed.extend(&group.members);
                group.links.retain(|link| !is_lost(link));
            }
        }
        changed
    }

    /// The engine takes a group with held bodies apart in every step in which one of its bodies is awake or was just taken.
    pub fn lean_on_held_bodies(&mut self, is_awake: impl Fn(usize) -> bool) -> Vec<usize> {
        let just_held = std::mem::take(&mut self.just_held);
        let leans = |group: &&Group| {
            group.links.iter().any(Link::is_to_a_held_body)
                && group.members.iter().any(|body| is_awake(*body) || just_held.contains(body))
        };
        self.by_id.values().filter(leans).filter_map(|group| group.members.front().copied()).collect()
    }

    pub fn build_again_around(&mut self, bodies: &[usize]) {
        self.fell_apart.clear();
        let changed: BTreeSet<usize> = bodies.iter().filter_map(|body| self.with_the_held(*body)).collect();
        for id in changed {
            self.build_again(id);
        }
        self.lend_nodes_to_the_stand_ins();
    }

    /// The nodes come back in another order than they went, and that decides which ones the next bodies get.
    fn lend_nodes_to_the_stand_ins(&mut self) {
        let bodies = std::mem::take(&mut self.stand_ins);
        let mut lent: Vec<(usize, usize)> =
            bodies.into_iter().map(|body| (self.node_of[body], self.nodes.take())).collect();
        lent.sort_by_key(|(node, _)| *node);
        for (_, lent) in lent {
            self.nodes.give_back(lent);
        }
    }

    /// The engine solves the groups as they were built. Those with the same held body become one only afterwards: the
    /// held bodies come one after the other, and each joins its groups to the one of its first link.
    pub fn meet_at_the_held(&mut self) {
        let mut joined = Joined::default();
        for (body, groups) in std::mem::take(&mut self.stand_ins_of).into_values() {
            let kept = joined.end_of(groups[0]).id;
            self.of_body[body] = kept;
            if let Some(group) = self.by_id.get_mut(&kept) {
                group.members.push_front(body);
            }
            for group in &groups[1..] {
                let gone = joined.end_of(*group).id;
                if gone != kept {
                    self.unite(kept, gone);
                    joined.join(gone, kept);
                }
            }
        }
    }

    /// A group that loses a link starts from nothing: each body takes an id of its own, and what still holds joins them.
    /// Both lists come out the other way round. A held body stands in for itself once for each of its links.
    fn build_again(&mut self, id: usize) {
        let Some(Group { members, links }) = self.by_id.remove(&id) else { return };
        self.ids.give_back(id);
        let stand_ins: Vec<usize> = links.iter().flat_map(Link::held).collect();
        let places = self.places_from_nothing(&members, &stand_ins);
        let own: Vec<usize> = places.iter().map(|_| self.ids.take()).collect();
        let mut ids_of_stand_ins = vec![0; stand_ins.len()];
        for (place, id) in places.iter().zip(&own) {
            match *place {
                Place::Own(body) => self.of_body[body] = *id,
                Place::StandIn(turn) => ids_of_stand_ins[turn] = *id,
            }
        }
        let ends = self.ends_of(&links, &ids_of_stand_ins);
        let mut joined = std::mem::take(&mut self.joined);
        joined.join_all(&ends);
        let last = |id: usize| joined.end_of(id).id;
        if own.iter().any(|id| last(*id) != last(own[0])) {
            self.fell_apart.extend(own.iter().map(|id| last(*id)));
        }
        for (place, id) in places.iter().zip(&own) {
            let group = self.by_id.entry(last(*id)).or_default();
            if let Place::Own(body) = *place {
                group.members.push_front(body);
                self.of_body[body] = last(*id);
            }
        }
        for (body, id) in stand_ins.iter().zip(ids_of_stand_ins) {
            self.of_body[*body] = UNPLACED;
            self.stand_ins_of.entry(self.node_of[*body]).or_insert_with(|| (*body, vec![])).1.push(last(id));
        }
        self.stand_ins.extend(stand_ins);
        for (link, ends) in links.iter().zip(&ends) {
            if let Some(group) = ends.iter().flatten().next().and_then(|id| self.by_id.get_mut(&last(*id))) {
                group.links.push_front(*link);
            }
        }
        joined.part(&own);
        self.joined = joined;
        for id in own {
            if !self.by_id.contains_key(&id) {
                self.ids.give_back(id);
            }
        }
    }

    fn places_from_nothing(&self, members: &VecDeque<usize>, stand_ins: &[usize]) -> Vec<Place> {
        let (mut held, free): (Vec<usize>, Vec<usize>) = members.iter().partition(|body| self.held.contains(body));
        held.retain(|body| !stand_ins.contains(body));
        held.sort_unstable_by_key(|body| Reverse(self.node_of[*body]));
        let stand_ins = (0..stand_ins.len()).rev().map(Place::StandIn);
        held.into_iter().map(Place::Own).chain(stand_ins).chain(free.into_iter().map(Place::Own)).collect()
    }

    fn ends_of(&self, links: &VecDeque<Link>, ids_of_stand_ins: &[usize]) -> Vec<[Option<usize>; 2]> {
        let mut next = ids_of_stand_ins.iter().copied();
        let mut id_of = |link: &Link, end: usize| {
            let body = link.bodies[end]?;
            if link.are_held[end] { next.next() } else { Some(self.of_body[body]) }
        };
        links.iter().map(|link| [id_of(link, 0), id_of(link, 1)]).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{Groups, Hold, JointId, Link, PLACES_AT_FIRST};
    use crate::math::{Quat, Transform, Vec3, vec3};
    use crate::{Balance, Body, Combine, Form, Locks, Scene, Settings, Shape, Sleep, Surface};

    fn touching(met: &[[usize; 2]]) -> Vec<Link> {
        met.iter()
            .map(|[a, b]| Link { hold: Hold::Touch((*a, *b)), bodies: [Some(*a), Some(*b)], are_held: [false; 2] })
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
    fn a_group_that_woke_in_the_middle_of_a_step_is_packed_behind_all_others() {
        const FILL_A_PACK: usize = 32;
        let chain: Vec<[usize; 2]> = (2..FILL_A_PACK + 2).map(|body| [body, body + 1]).collect();
        let mut groups = groups(FILL_A_PACK + 4, &[&[[0, 1]], &chain[..]].concat());
        let [woken, chained, alone] = [0, 2, FILL_A_PACK + 3].map(|body| groups.of(body).expect("a group"));
        let packed = |groups: &Groups| groups.packed(&mut vec![woken, chained, alone], &mut [woken, chained]);
        assert_eq!(packed(&groups), [vec![woken, chained], vec![alone]]);
        groups.note_who_is_listed_last([1]);
        assert_eq!(packed(&groups), [vec![chained], vec![alone, woken]]);
        groups.note_who_is_listed_last([]);
        assert_eq!(packed(&groups), [vec![woken, chained], vec![alone]]);
    }

    #[test]
    fn what_falls_apart_is_no_whole_group_until_the_next_time_groups_are_built() {
        let mut groups = groups(4, &[[0, 1], [1, 2], [0, 2], [2, 3]]);
        let whole = |groups: &Groups| groups.members_of_whole_groups_with(|_| true).len();
        part(&mut groups, Hold::Touch((0, 2)));
        assert_eq!(whole(&groups), 4);
        part(&mut groups, Hold::Touch((2, 3)));
        assert_eq!(whole(&groups), 0);
        groups.build_again_around(&[]);
        assert_eq!(whole(&groups), 3);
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
        let ground = Link { hold: Hold::Touch((3, 9)), bodies: [Some(3), None], are_held: [false; 2] };
        groups.connect(&[ground]);
        let order = |groups: &Groups| groups.touches().map(|(_, key)| key).collect::<Vec<_>>();
        assert_eq!(groups.by_id[&0].members, [0, 1, 2, 3]);
        assert_eq!(order(&groups), [(3, 9), (1, 2), (0, 1), (2, 3)]);
        part(&mut groups, ground.hold);
        assert_eq!(groups.by_id[&0].members, [3, 2, 1, 0]);
        assert_eq!(order(&groups), [(2, 3), (0, 1), (1, 2)]);
    }

    #[test]
    fn what_lies_on_the_same_held_body_is_solved_apart_and_becomes_one_group_afterwards() {
        let mut groups = groups(3, &[]);
        let on_the_held = touching(&[[0, 1], [0, 2]]).into_iter().map(|link| Link { are_held: [true, false], ..link });
        groups.hold(0, true);
        groups.connect(&on_the_held.collect::<Vec<_>>());
        groups.build_again_around(&[1]);
        assert_eq!([0, 1, 2].map(|body| groups.of(body)), [None, Some(0), Some(2)]);
        groups.meet_at_the_held();
        assert_eq!([0, 1, 2].map(|body| groups.of(body)), [None, Some(2), Some(2)]);
    }

    #[test]
    fn held_bodies_meet_in_the_order_of_their_nodes() {
        let on_the_held = [[0, 2], [0, 3], [1, 4], [1, 5]];
        let on_the_last_to_meet = |come_back: [usize; 2]| {
            let mut groups = groups(6, &[]);
            groups.remove_bodies(&[0, 1]);
            for body in come_back {
                groups.add_body(body);
            }
            for body in [0, 1] {
                groups.hold(body, true);
            }
            let links = touching(&on_the_held).into_iter().map(|link| Link { are_held: [true, false], ..link });
            groups.connect(&links.collect::<Vec<_>>());
            groups.build_again_around(&[2, 4]);
            let of_each = [2, 3, 4, 5].map(|body| groups.of(body));
            groups.meet_at_the_held();
            let last = Some(groups.ids.take());
            of_each.iter().position(|id| *id == last).map(|place| on_the_held[place][0])
        };
        assert_eq!([on_the_last_to_meet([0, 1]), on_the_last_to_meet([1, 0])], [Some(0), Some(1)]);
    }

    #[test]
    fn stand_ins_change_which_node_the_next_body_gets() {
        let mut groups = groups(2, &[]);
        groups.hold(0, true);
        groups.connect(&[Link { are_held: [true, false], ..touching(&[[0, 1]])[0] }]);
        let ground = Link { hold: Hold::Touch((0, 9)), bodies: [Some(0), None], are_held: [true, false] };
        groups.connect(&[ground]);
        groups.build_again_around(&[1]);
        groups.add_body(2);
        assert_eq!(groups.node_of, [0, 1, 3]);
    }

    #[test]
    fn a_joint_between_two_held_bodies_makes_them_one_group() {
        let mut groups = groups(2, &[]);
        for body in [0, 1] {
            groups.hold(body, true);
        }
        groups.connect(&[Link { hold: Hold::Joint(JointId(1)), bodies: [Some(0), Some(1)], are_held: [true; 2] }]);
        assert_eq!(groups.of_body, [0, 0]);
    }

    #[test]
    fn a_player_that_is_held_and_let_go_keeps_the_joints_in_the_order_of_the_engine() {
        let joints = [
            [0, 9],
            [3, 5],
            [7, 8],
            [10, 9],
            [12, 10],
            [13, 4],
            [4, 1],
            [11, 13],
            [6, 1],
            [1, 9],
            [8, 1],
            [2, 0],
            [5, 6],
        ];
        let mut groups = groups(14, &joints);
        let order = |groups: &Groups| {
            let number = |key| joints.iter().position(|[a, b]| (*a, *b) == key).expect("a joint") + 1;
            groups.touches().map(|(_, key)| number(key)).collect::<Vec<_>>()
        };
        assert_eq!(order(&groups), [13, 2, 12, 11, 3, 10, 9, 8, 7, 6, 5, 4, 1]);
        (0..14).for_each(|limb| groups.hold(limb, true));
        for _ in 0..3 {
            groups.connect(&[]);
            groups.build_again_around(&[0]);
            assert!((0..14).all(|limb| groups.of(limb).is_none()));
            groups.meet_at_the_held();
        }
        (0..14).for_each(|limb| groups.hold(limb, false));
        groups.connect(&[]);
        assert_eq!(order(&groups), [8, 5, 13, 2, 11, 10, 9, 7, 6, 3, 4, 12, 1]);
        let group = groups.of(0).expect("a group");
        assert_eq!(groups.by_id[&group].members, [13, 11, 12, 10, 9, 8, 6, 5, 3, 4, 1, 7, 2, 0]);
    }

    #[test]
    fn bodies_get_their_ids_in_the_order_they_came() {
        let mut groups = groups(3, &[]);
        groups.remove_bodies(&[1, 2]);
        groups.add_body(2);
        groups.add_body(1);
        groups.connect(&[]);
        assert_eq!(groups.of_body, [0, 1, 2]);
    }

    #[test]
    fn places_come_back_in_the_order_in_which_bodies_and_copies_left() {
        let mut groups = groups(2, &[]);
        let [first, second, third] = [(); 3].map(|()| groups.take_a_passing_place());
        for (place, bodies_gone_before) in [(first, 0), (second, 1), (third, 2)] {
            groups.leave_a_passing_place(place, bodies_gone_before);
        }
        let of_bodies = [groups.node_of[0], groups.node_of[1]];
        groups.remove_bodies(&[0, 1]);
        let again = [(); 5].map(|()| groups.take_a_passing_place());
        assert_eq!(again, [third, of_bodies[1], second, of_bodies[0], first]);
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

    #[test]
    fn a_second_place_for_a_held_body_can_be_one_too_many_and_the_new_ids_come_first() {
        let mut groups = groups(1, &[]);
        groups.add_bodies_elsewhere(PLACES_AT_FIRST - 2);
        groups.add_body(1);
        groups.make_room(0, &[], &[]);
        groups.connect(&[]);
        groups.hold(1, true);
        groups.make_room(1, &[], &[]);
        groups.make_ids();
        groups.add_body(2);
        groups.connect(&[]);
        assert_eq!(groups.of_body, [0, PLACES_AT_FIRST - 1, PLACES_AT_FIRST]);
    }

    #[test]
    fn new_ids_come_before_those_of_bodies_that_leave_in_the_same_step() {
        let mut groups = groups(3, &[]);
        groups.make_room(PLACES_AT_FIRST, &[], &[]);
        groups.remove_bodies(&[2]);
        groups.make_ids();
        groups.add_body(3);
        groups.connect(&[]);
        assert_eq!(groups.of(3), Some(PLACES_AT_FIRST));
    }

    fn block(scene: &mut Scene, at: Vec3, is_kinematic: bool) -> usize {
        const FORM: Form = Form::Box { half: vec3(0.5, 0.5, 0.5) };
        let mut body = Body {
            center_to_world: Transform { rotation: Quat::IDENTITY, position: at },
            center_in_body: Transform::IDENTITY,
            center_before: None,
            velocity: Vec3::ZERO,
            spin: Vec3::ZERO,
            mass: 1.0,
            inverse_mass: 1.0,
            inverse_inertia: vec3(1.0, 1.0, 1.0),
            drag: 0.0,
            spin_drag: 0.05,
            top_spin: 7.0,
            locks: Locks::default(),
            gravity: true,
            is_kinematic,
            layer: 0,
            push: Vec3::ZERO,
            spin_push: Vec3::ZERO,
            kick: Vec3::ZERO,
            spin_kick: Vec3::ZERO,
            sleep: if is_kinematic { Sleep::RESTING } else { Sleep::default() },
        };
        body.set_balance(&Balance::of(1.0, [(&FORM, Transform::IDENTITY)]));
        let body = Some(scene.add(body));
        let (friction_combine, bounce_combine) = (Combine::Average, Combine::Average);
        let surface =
            Surface { static_friction: 0.6, dynamic_friction: 0.6, bounce: 0.0, friction_combine, bounce_combine };
        let place = Transform::IDENTITY;
        scene.add_shape(Shape {
            body,
            layer: 0,
            place,
            form: FORM,
            surface,
            is_trigger: false,
            hears_lasting_touches: true,
        })
    }

    #[test]
    fn a_held_body_counts_as_held_before_it_touches_anything() {
        let mut scene = Scene::new(Settings::default());
        let bodies = [true, false].map(|is_kinematic| {
            let shape = block(&mut scene, vec3(0.0, if is_kinematic { 9.0 } else { 0.0 }, 0.0), is_kinematic);
            scene.shapes[shape].body.expect("a body")
        });
        scene.step();
        assert_eq!(bodies.map(|body| scene.groups.of(body).is_some()), [false, true]);
    }

    #[test]
    fn a_body_on_held_ones_that_a_script_wakes_gets_its_touches_the_other_way_round() {
        let mut scene = Scene::new(Settings::default());
        for x in [-0.6, 0.6] {
            block(&mut scene, vec3(x, 0.0, 0.0), true);
        }
        let own = block(&mut scene, vec3(0.0, 1.0, 0.0), false);
        let own = scene.shapes[own].body.expect("a body");
        let order = |scene: &Scene| scene.groups.touches().map(|(_, key)| key).collect::<Vec<_>>();
        while !scene.bodies[own].sleep.asleep {
            scene.step();
        }
        scene.step();
        let asleep = order(&scene);
        scene.step();
        assert_eq!((order(&scene), asleep.len()), (asleep.clone(), 2));
        scene.bodies[own].sleep.disturb();
        scene.step();
        assert_eq!(order(&scene), asleep.into_iter().rev().collect::<Vec<_>>());
    }
}

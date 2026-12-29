use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, VecDeque};

use crate::population::JointId;
use crate::rounds::Bodies;

const UNPLACED: usize = usize::MAX;
const GONE: usize = usize::MAX - 1;
const PLACES_AT_FIRST: usize = 1024;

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

    fn free(&self) -> impl Iterator<Item = usize> {
        self.bodies.into_iter().zip(self.are_held).filter_map(|(body, is_held)| body.filter(|_| !is_held))
    }

    fn is_a_joint_between_held_bodies(&self) -> bool {
        matches!(self.hold, Hold::Joint(_)) && self.free().next().is_none()
    }

    fn held(&self) -> impl Iterator<Item = usize> {
        self.bodies.into_iter().zip(self.are_held).filter_map(|(body, is_held)| body.filter(|_| is_held))
    }
}

#[derive(Clone, Debug, Default)]
struct Group {
    members: VecDeque<usize>,
    held: BTreeSet<usize>,
    links: VecDeque<Link>,
    let_down: Vec<usize>,
}

#[derive(Clone, Copy, Debug)]
struct StandIn {
    held: usize,
    end: End,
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

fn end_of(joined_to: &BTreeMap<usize, usize>, id: usize) -> End {
    let chain = std::iter::successors(Some(id), |id| joined_to.get(id).copied());
    chain.fold(End { id, chain: 0 }, |end, id| End { id, chain: end.chain + 1 })
}

/// Which contacts share a batch changes the last bits, and the batches follow the groups' ids and the order of their
/// members, so both are kept exactly as the engine does it.
#[derive(Clone, Debug, Default)]
pub struct Groups {
    switched: Vec<(usize, bool)>,
    unplaced: Vec<usize>,
    stand_ins: Vec<StandIn>,
    ids: Ids,
    of_body: Vec<usize>,
    by_id: BTreeMap<usize, Group>,
    resting_joints: Vec<Link>,
    parted: Vec<usize>,
    woken_last: BTreeSet<usize>,
    pub(crate) bodies_elsewhere: usize,
    times_doubled: u32,
}

impl Groups {
    pub fn add_body(&mut self, body: usize) {
        if self.of_body.len() <= body {
            self.of_body.resize(body + 1, GONE);
        }
        self.wait_for_a_place(body);
    }

    /// A body that is held or let go takes a second place until the next step, and one that leaves keeps its own as long.
    pub fn make_room(&mut self) {
        let here = self.of_body.iter().filter(|group| **group != GONE).count();
        let taken = self.bodies_elsewhere + here + self.switched.len();
        while taken > PLACES_AT_FIRST << self.times_doubled {
            let places = PLACES_AT_FIRST << self.times_doubled;
            self.ids.grow(places..2 * places);
            self.times_doubled += 1;
        }
    }

    fn wait_for_a_place(&mut self, body: usize) {
        self.of_body[body] = UNPLACED;
        self.unplaced.push(body);
    }

    pub fn remove_bodies(&mut self, bodies: &[usize]) {
        let mut empty = BTreeSet::new();
        self.resting_joints.retain(|link| !link.held().any(|body| bodies.contains(&body)));
        self.unplaced.retain(|body| !bodies.contains(body));
        for body in bodies {
            let id = std::mem::replace(&mut self.of_body[*body], GONE);
            let Some(group) = self.by_id.get_mut(&id) else { continue };
            group.members.retain(|member| member != body);
            group.held.remove(body);
            if group.members.is_empty() && group.held.is_empty() {
                empty.insert(id);
            }
        }
        for id in empty {
            self.by_id.remove(&id);
            self.ids.give_back(id);
        }
    }

    /// The engine joins a held body like any other, so its id can stay, and only then takes it out of the group. It gets
    /// an id back when nothing touches it any more.
    pub fn connect(&mut self, new: &[Link]) {
        self.switch();
        let (resting, new): (Vec<Link>, Vec<Link>) = std::mem::take(&mut self.resting_joints)
            .into_iter()
            .chain(new.iter().copied())
            .partition(Link::is_a_joint_between_held_bodies);
        self.resting_joints = resting;
        for body in new.iter().flat_map(|link| link.bodies).flatten() {
            if self.of_body[body] == UNPLACED {
                self.place(body);
            }
        }
        for link in &new {
            let mut bodies = link.bodies.into_iter().flatten().filter_map(|body| self.with_the_held(body));
            let (Some(kept), other) = (bodies.next(), bodies.next()) else { continue };
            let Some(group) = self.by_id.get_mut(&kept) else { continue };
            group.links.push_front(*link);
            if let Some(gone) = other {
                self.unite(kept, gone);
            }
        }
        for body in new.iter().flat_map(Link::held) {
            self.lend(body);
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

    /// The contacts a body already had stay where they are when it is held or let go: it only leaves their groups or
    /// joins them, and nothing is built again for it.
    fn switch(&mut self) {
        let mut let_go = BTreeSet::new();
        for (body, on) in std::mem::take(&mut self.switched) {
            let links = self.by_id.values_mut().flat_map(|group| &mut group.links).chain(&mut self.resting_joints);
            let mut is_touched = false;
            for link in links {
                if let Some(end) = link.bodies.iter().position(|end| *end == Some(body)) {
                    link.are_held[end] = on;
                    is_touched = true;
                }
            }
            if on && is_touched {
                self.lend(body);
                let_go.remove(&body);
            } else if !on && self.is_lent(body) {
                let_go.insert(body);
            } else if !on && self.of_body[body] == UNPLACED && !self.unplaced.contains(&body) {
                self.unplaced.push(body);
            }
        }
        for body in let_go {
            if let Some(group) = self.by_id.get_mut(&self.of_body[body]) {
                group.held.remove(&body);
                group.members.push_front(body);
            }
        }
        self.let_joints_between_held_bodies_rest();
    }

    /// The engine has nothing to solve for a joint between two held bodies, so it ties no group together until one of
    /// them is let go.
    fn let_joints_between_held_bodies_rest(&mut self) {
        let links = self.by_id.values().flat_map(|group| &group.links);
        let mut resting: Vec<Link> = links.filter(|link| link.is_a_joint_between_held_bodies()).copied().collect();
        resting.sort_by_key(|link| link.hold);
        let holds: Vec<Hold> = resting.iter().map(|link| link.hold).collect();
        let parted = self.drop_links(&holds);
        self.parted.extend(parted);
        self.resting_joints.extend(resting);
    }

    fn lend(&mut self, body: usize) {
        if let Some(group) = self.by_id.get_mut(&self.of_body[body]) {
            group.members.retain(|member| *member != body);
            group.held.insert(body);
        }
    }

    fn is_lent(&self, body: usize) -> bool {
        self.by_id.get(&self.of_body[body]).is_some_and(|group| group.held.contains(&body))
    }

    fn unite(&mut self, kept: usize, gone: usize) {
        if kept == gone {
            return;
        }
        let Some(Group { members, held, links, let_down }) = self.by_id.remove(&gone) else { return };
        for body in members.iter().chain(&held) {
            self.of_body[*body] = kept;
        }
        if let Some(group) = self.by_id.get_mut(&kept) {
            group.members.extend(members);
            group.held.extend(held);
            group.links.extend(links);
            group.let_down.extend(let_down);
        }
        self.ids.give_back(gone);
    }

    fn place(&mut self, body: usize) {
        self.of_body[body] = self.ids.take();
        self.by_id.insert(self.of_body[body], Group { members: [body].into(), ..Group::default() });
    }

    pub fn of(&self, body: usize) -> Option<usize> {
        self.with_the_held(body).filter(|_| !self.is_lent(body))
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

    /// The engine finds who touches a sleeping body only after it has listed the groups that are awake. A group that such
    /// a touch wakes or lets grow is listed behind all others in that step.
    pub fn note_who_woke(&mut self, bodies: impl IntoIterator<Item = usize>) {
        self.woken_last = bodies.into_iter().filter_map(|body| self.of(body)).collect();
    }

    fn rank(&self, id: usize) -> (bool, usize) {
        (self.woken_last.contains(&id), id)
    }

    /// The engine hands groups to its threads in packs, and four constraints solved at once always share a pack.
    pub fn packed(&self, awake: &BTreeSet<usize>, constrained: &BTreeSet<usize>) -> Vec<Vec<usize>> {
        const FULL_FROM: usize = 32;
        let mut packs = vec![vec![]];
        let (mut bodies, mut has_constraints) = (0, false);
        let mut awake: Vec<usize> = awake.iter().copied().collect();
        awake.sort_by_key(|group| self.rank(*group));
        for group in &awake {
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

    pub fn members_from_the_last(&self) -> impl Iterator<Item = usize> {
        self.by_id.values().rev().flat_map(|group| group.members.iter().copied())
    }

    pub fn drop_links(&mut self, lost: &[Hold]) -> Vec<usize> {
        let mut changed = Vec::new();
        self.resting_joints.retain(|link| !lost.contains(&link.hold));
        for group in self.by_id.values_mut() {
            let is_lost = |link: &Link| lost.contains(&link.hold);
            if group.links.iter().any(is_lost) {
                changed.extend(group.members.iter().chain(&group.held));
                group.let_down.extend(group.links.iter().filter(|link| is_lost(link)).flat_map(Link::held));
                group.links.retain(|link| !is_lost(link));
            }
        }
        changed
    }

    pub fn lean_on_held_bodies(&self, is_awake: impl Fn(usize) -> bool) -> impl Iterator<Item = usize> {
        let leans = move |group: &&Group| {
            group.links.iter().any(Link::is_to_a_held_body) && group.members.iter().any(|body| is_awake(*body))
        };
        self.by_id.values().filter(leans).filter_map(|group| group.members.front().copied())
    }

    pub fn build_again_around(&mut self, bodies: &[usize]) {
        let parted = std::mem::take(&mut self.parted);
        let changed = bodies.iter().chain(&parted).filter_map(|body| self.with_the_held(*body));
        let changed: BTreeSet<usize> = changed.collect();
        for id in changed {
            self.build_again(id);
        }
    }

    /// The engine solves the groups as they were built. Those that lie on the same held body become one only afterwards.
    pub fn meet_at_the_held(&mut self) {
        let mut joined_to = BTreeMap::new();
        let mut first_of: BTreeMap<usize, End> = BTreeMap::new();
        let further = |joined_to: &BTreeMap<usize, usize>, end: End| {
            let last = end_of(joined_to, end.id);
            End { id: last.id, chain: end.chain + last.chain - 1 }
        };
        let mut stand_ins = std::mem::take(&mut self.stand_ins);
        stand_ins.sort_by_key(|own| own.held);
        for StandIn { held, end } in stand_ins {
            let first = *first_of.entry(held).or_insert(end);
            let (short, long) = short_and_long(further(&joined_to, first), further(&joined_to, end));
            if short.id != long.id {
                self.unite(long.id, short.id);
                joined_to.insert(short.id, long.id);
            }
            self.of_body[held] = long.id;
            self.by_id.entry(long.id).or_default().held.insert(held);
        }
    }

    /// A group that loses a link starts from nothing: each body takes an id of its own, and what still holds joins them.
    /// Both lists come out the other way round. A held body stands in for itself once for each of its contacts.
    fn build_again(&mut self, id: usize) {
        let Some(Group { members, held, links, let_down }) = self.by_id.remove(&id) else { return };
        self.ids.give_back(id);
        let is_touched = |body: &usize| links.iter().any(|link| link.held().any(|held| held == *body));
        let left = let_down.into_iter().filter(|body| held.contains(body) && !is_touched(body));
        let left: Vec<(usize, usize)> = left.map(|body| (body, self.ids.take())).collect();
        for body in &held {
            self.of_body[*body] = UNPLACED;
        }
        let stand_ins: Vec<Option<usize>> =
            links.iter().rev().map(|link| link.is_to_a_held_body().then(|| self.ids.take())).collect();
        for body in &members {
            self.of_body[*body] = self.ids.take();
        }
        let own: Vec<usize> = members.iter().map(|body| self.of_body[*body]).collect();
        let mut joined_to: BTreeMap<usize, usize> = BTreeMap::new();
        for (link, stand_in) in links.iter().zip(stand_ins.iter().rev()) {
            let id_of = |(body, is_held): (Option<usize>, bool)| {
                if is_held { *stand_in } else { body.map(|body| self.of_body[body]) }
            };
            let [Some(a), Some(b)] = [0, 1].map(|end| id_of((link.bodies[end], link.are_held[end]))) else {
                continue;
            };
            let (short, long) = short_and_long(end_of(&joined_to, a), end_of(&joined_to, b));
            if short.id != long.id {
                joined_to.insert(short.id, long.id);
            }
        }
        for (link, stand_in) in links.iter().zip(stand_ins.iter().rev()) {
            let ends = link.held().zip(*stand_in).map(|(held, id)| StandIn { held, end: end_of(&joined_to, id) });
            self.stand_ins.extend(ends);
        }
        for (body, id) in members.iter().zip(&own) {
            let id = end_of(&joined_to, *id).id;
            self.of_body[*body] = id;
            self.by_id.entry(id).or_default().members.push_front(*body);
        }
        for link in &links {
            let group = link.free().next().and_then(|body| self.by_id.get_mut(&self.of_body[body]));
            if let Some(group) = group {
                group.links.push_front(*link);
            }
        }
        for (body, id) in left {
            self.of_body[body] = id;
            self.by_id.insert(id, Group { members: [body].into(), ..Group::default() });
        }
        for id in stand_ins.into_iter().flatten().chain(own) {
            if !self.by_id.contains_key(&id) {
                self.ids.give_back(id);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Groups, Hold, Link, PLACES_AT_FIRST};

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
        let awake = [woken, chained, alone].into();
        let constrained = [woken, chained].into();
        assert_eq!(groups.packed(&awake, &constrained), [vec![woken, chained], vec![alone]]);
        groups.note_who_woke([1]);
        assert_eq!(groups.packed(&awake, &constrained), [vec![chained], vec![alone, woken]]);
        groups.note_who_woke([]);
        assert_eq!(groups.packed(&awake, &constrained), [vec![woken, chained], vec![alone]]);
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
        groups.connect(&on_the_held.collect::<Vec<_>>());
        groups.build_again_around(&[1]);
        assert_eq!([0, 1, 2].map(|body| groups.of(body)), [None, Some(0), Some(2)]);
        groups.meet_at_the_held();
        assert_eq!([0, 1, 2].map(|body| groups.of(body)), [None, Some(2), Some(2)]);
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
        groups.bodies_elsewhere = PLACES_AT_FIRST - 2;
        groups.add_body(1);
        groups.make_room();
        groups.connect(&[]);
        groups.hold(1, true);
        groups.make_room();
        groups.add_body(2);
        groups.connect(&[]);
        assert_eq!(groups.of_body, [0, 1, PLACES_AT_FIRST]);
    }
}

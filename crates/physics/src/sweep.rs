use std::collections::BTreeMap;

use crate::bounds::Bounds;

const LOWEST: usize = usize::MAX - 1;
const HIGHEST: usize = usize::MAX;
const AXES: usize = 3;

/// Pairs come out in the engine's own order. The order numbers the contacts, and the numbers decide how they are solved.
#[derive(Clone, Debug)]
pub struct Sweep {
    axes: [Axis; AXES],
    pairs: BTreeMap<(usize, usize), State>,
    leaving: Vec<usize>,
}

#[derive(Clone, Debug)]
struct Axis {
    values: Vec<u32>,
    ends: Vec<End>,
    places: Vec<[usize; 2]>,
}

#[derive(Clone, Copy, Debug)]
struct End {
    shape: usize,
    is_high: bool,
}

impl End {
    fn value(self, bounds: &[Bounds], axis: usize) -> u32 {
        let own = &bounds[self.shape];
        if self.is_high { own.high[axis] } else { own.low[axis] }
    }
}

#[derive(Clone, Copy, Debug, Default)]
struct State {
    is_new: bool,
    is_lost: bool,
    is_listed: bool,
}

#[derive(Debug, Default)]
pub struct Changes {
    pub met: Vec<(usize, usize)>,
    pub lost: Vec<(usize, usize)>,
}

enum Change {
    Met(usize, usize),
    Lost(usize, usize),
}

impl Default for Sweep {
    fn default() -> Self {
        let end = |shape: usize| End { shape, is_high: shape == HIGHEST };
        let axis = || Axis { values: vec![0, u32::MAX], ends: vec![end(LOWEST), end(HIGHEST)], places: vec![] };
        Self { axes: std::array::from_fn(|_| axis()), pairs: BTreeMap::new(), leaving: vec![] }
    }
}

impl Sweep {
    pub fn pairs_of(&self, body_of: impl Fn(usize) -> Option<usize>, bodies: [usize; 2]) -> Vec<(usize, usize)> {
        let [a, b] = bodies.map(Some);
        let are_theirs = |(one, other): &&(usize, usize)| {
            let owners = [body_of(*one), body_of(*other)];
            owners == [a, b] || owners == [b, a]
        };
        self.pairs.keys().filter(are_theirs).copied().collect()
    }

    pub fn pairs_with(&self, shape: usize) -> Vec<(usize, usize)> {
        self.pairs.keys().filter(|key| key.0 == shape || key.1 == shape).copied().collect()
    }

    pub fn remove(&mut self, shape: usize) {
        self.leaving.push(shape);
        self.pairs.retain(|(a, b), _| *a != shape && *b != shape);
    }

    pub fn update(&mut self, bounds: &[Bounds], bodies: &[Option<usize>], created: &[usize]) -> Changes {
        for line in &mut self.axes {
            line.remove(&self.leaving);
        }
        self.leaving.clear();
        let can_meet = |a: usize, b: usize| (bodies[a].is_some() || bodies[b].is_some()) && bodies[a] != bodies[b];
        let mut listed = Vec::new();
        for axis in 0..AXES {
            for change in self.pass(axis, bounds, &can_meet) {
                match change {
                    Change::Met(a, b) => self.meet(a, b, &mut listed),
                    Change::Lost(a, b) => self.lose(a, b, &mut listed),
                }
            }
        }
        self.create(created, bounds, &can_meet, &mut listed);
        self.changes(&listed)
    }

    fn pass(&mut self, axis: usize, bounds: &[Bounds], can_meet: &impl Fn(usize, usize) -> bool) -> Vec<Change> {
        let others = [(axis + 1) % AXES, (axis + 2) % AXES];
        let crosses = |a: usize, b: usize| others.iter().all(|axis| self.axes[*axis].crosses(a, b)) && can_meet(a, b);
        let line = &self.axes[axis];
        let last = line.ends.len() - 1;
        let mut sorted: Vec<(u32, End)> = vec![(line.values[0], line.ends[0])];
        let mut changes = Vec::new();
        for end in &line.ends[1..last] {
            let own = &bounds[end.shape];
            let value = end.value(bounds, axis);
            let place = sorted.partition_point(|(other, _)| *other <= value);
            for (_, passed) in sorted[place..].iter().rev().filter(|(_, passed)| passed.is_high != end.is_high) {
                if passed.shape == end.shape || !crosses(end.shape, passed.shape) {
                    continue;
                }
                if end.is_high {
                    changes.push(Change::Lost(end.shape, passed.shape));
                } else if bounds[passed.shape].low[axis] < own.high[axis] {
                    changes.push(Change::Met(end.shape, passed.shape));
                }
            }
            sorted.insert(place, (value, *end));
        }
        sorted.push((line.values[last], line.ends[last]));
        let line = &mut self.axes[axis];
        (line.values, line.ends) = sorted.into_iter().unzip();
        line.find_places();
        changes
    }

    fn create(
        &mut self,
        created: &[usize],
        bounds: &[Bounds],
        can_meet: &impl Fn(usize, usize) -> bool,
        listed: &mut Vec<(usize, usize)>,
    ) {
        if created.is_empty() {
            return;
        }
        let ends_of = |shape: &usize| [false, true].map(|is_high| End { shape: *shape, is_high });
        // The engine sorts all three axes with one sorter, so ties keep the order of the axis before.
        let mut ends: Vec<End> = created.iter().flat_map(ends_of).collect();
        for (axis, line) in self.axes.iter_mut().enumerate() {
            ends.sort_by_key(|end| end.value(bounds, axis));
            line.insert(&ends, bounds, axis);
        }
        let lows = self.axes[0].ends.iter().filter(|end| !end.is_high && end.shape < bounds.len());
        let (new, old): (Vec<usize>, Vec<usize>) = lows.map(|end| end.shape).partition(|shape| created.contains(shape));
        for (index, shape) in new.iter().enumerate() {
            self.meet_from(*shape, &new[index + 1..], can_meet, listed);
        }
        for shape in &new {
            self.meet_from(*shape, &old, can_meet, listed);
        }
        for shape in &old {
            self.meet_from(*shape, &new, can_meet, listed);
        }
    }

    fn meet_from(
        &mut self,
        shape: usize,
        others: &[usize],
        can_meet: &impl Fn(usize, usize) -> bool,
        listed: &mut Vec<(usize, usize)>,
    ) {
        let [low, high] = self.axes[0].places[shape];
        for other in others {
            let start = self.axes[0].places[*other][0];
            if start < low {
                continue;
            }
            if start > high {
                break;
            }
            let crosses = self.axes[1].crosses(shape, *other) && self.axes[2].crosses(shape, *other);
            if crosses && can_meet(shape, *other) {
                self.meet(shape, *other, listed);
            }
        }
    }

    fn meet(&mut self, a: usize, b: usize, listed: &mut Vec<(usize, usize)>) {
        let key = (a.min(b), a.max(b));
        let state = self.pairs.entry(key).or_insert_with(|| {
            listed.push(key);
            State { is_new: true, is_lost: false, is_listed: true }
        });
        state.is_lost = false;
    }

    fn lose(&mut self, a: usize, b: usize, listed: &mut Vec<(usize, usize)>) {
        let key = (a.min(b), a.max(b));
        if let Some(state) = self.pairs.get_mut(&key) {
            if !state.is_listed {
                state.is_listed = true;
                listed.push(key);
            }
            state.is_lost = true;
        }
    }

    fn changes(&mut self, listed: &[(usize, usize)]) -> Changes {
        let mut found = Changes::default();
        for key in listed {
            let Some(state) = self.pairs.get_mut(key) else { continue };
            match (state.is_lost, state.is_new) {
                (true, is_new) => {
                    self.pairs.remove(key);
                    if !is_new {
                        found.lost.push(*key);
                    }
                }
                (false, is_new) => {
                    *state = State::default();
                    if is_new {
                        found.met.push(*key);
                    }
                }
            }
        }
        found
    }
}

impl Axis {
    fn crosses(&self, a: usize, b: usize) -> bool {
        let ([low_a, high_a], [low_b, high_b]) = (self.places[a], self.places[b]);
        high_b >= low_a && high_a >= low_b
    }

    fn find_places(&mut self) {
        let last = self.ends.len() - 1;
        for (index, end) in self.ends.iter().enumerate().take(last).skip(1) {
            self.places[end.shape][usize::from(end.is_high)] = index;
        }
    }

    fn remove(&mut self, shapes: &[usize]) {
        if shapes.is_empty() {
            return;
        }
        let kept = |(_, end): &(u32, End)| !shapes.contains(&end.shape);
        (self.values, self.ends) = self.values.drain(..).zip(self.ends.drain(..)).filter(kept).unzip();
        self.find_places();
    }

    fn insert(&mut self, sorted: &[End], bounds: &[Bounds], axis: usize) {
        let mut new: Vec<(u32, End)> = sorted.iter().map(|end| (end.value(bounds, axis), *end)).collect();
        let mut old: Vec<(u32, End)> = self.values.drain(..).zip(self.ends.drain(..)).collect();
        let mut merged = Vec::with_capacity(old.len() + new.len());
        merged.extend(old.pop());
        while let Some((value, end)) = new.last() {
            let fits = |below: &(u32, End)| if end.is_high { below.0 <= *value } else { below.0 < *value };
            let next = if old.last().is_none_or(fits) { new.pop() } else { old.pop() };
            merged.extend(next);
        }
        merged.extend(old.into_iter().rev());
        merged.reverse();
        (self.values, self.ends) = merged.into_iter().unzip();
        self.places.resize(bounds.len(), [0, 0]);
        self.find_places();
    }
}

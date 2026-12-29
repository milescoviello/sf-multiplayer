use std::collections::BTreeMap;

use crate::bounds::Bounds;

const LOWEST: usize = LARGEST_SHAPE - 1;
const HIGHEST: usize = LARGEST_SHAPE;
const LARGEST_SHAPE: usize = (u32::MAX >> 1) as usize;
const AXES: usize = 3;

/// Pairs come out in the engine's own order. The order numbers the contacts, and the numbers decide how they are solved.
#[derive(Clone, Debug)]
pub struct Sweep {
    axes: [Axis; AXES],
    pairs: BTreeMap<(usize, usize), State>,
    leaving: Vec<usize>,
}

#[derive(Clone, Debug, Default)]
struct Axis {
    ends: Vec<Placed>,
    places: Vec<[u32; 2]>,
}

#[derive(Clone, Copy, Debug)]
struct End(u32);

#[derive(Clone, Copy, Debug)]
struct Placed(u64);

impl Placed {
    fn at(value: u32, end: End) -> Self {
        Self(u64::from(value) << u32::BITS | u64::from(end.0))
    }

    fn end(self) -> End {
        End(self.0 as u32)
    }

    fn value(self) -> u32 {
        (self.0 >> u32::BITS) as u32
    }
}

impl End {
    fn of(shape: usize, is_high: bool) -> Self {
        Self((shape as u32) << 1 | u32::from(is_high))
    }

    fn shape(self) -> usize {
        self.0 as usize >> 1
    }

    fn is_high(self) -> bool {
        self.0 & 1 == 1
    }

    fn is_like(self, other: Self) -> bool {
        (self.0 ^ other.0) & 1 == 0
    }

    fn value(self, bounds: &[Bounds], axis: usize) -> u32 {
        let own = &bounds[self.shape()];
        if self.is_high() { own.high[axis] } else { own.low[axis] }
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
        let ends = [Placed::at(0, End::of(LOWEST, false)), Placed::at(u32::MAX, End::of(HIGHEST, true))];
        let axis = || Axis { ends: ends.to_vec(), places: vec![] };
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

    pub fn update(
        &mut self,
        bounds: &[Bounds],
        body_of: impl Fn(usize) -> Option<usize>,
        created: &[usize],
    ) -> Changes {
        for line in &mut self.axes {
            line.remove(&self.leaving);
        }
        self.leaving.clear();
        let can_meet = |a: usize, b: usize| body_of(a) != body_of(b);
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
        let mut changes = Vec::new();
        let mut line = std::mem::take(&mut self.axes[axis]);
        let others = [(axis + 1) % AXES, (axis + 2) % AXES].map(|axis| &self.axes[axis]);
        let crosses = |a: usize, b: usize| others.iter().all(|line| line.crosses(a, b)) && can_meet(a, b);
        let mut has_moved = false;
        let last = line.ends.len() - 1;
        let ends = &mut line.ends[..last];
        for index in 1..last {
            let end = ends[index].end();
            let value = end.value(bounds, axis);
            let mut place = index;
            while place > 0 && ends[place - 1].value() > value {
                ends[place] = ends[place - 1];
                place -= 1;
                let passed = ends[place].end();
                if passed.is_like(end) {
                    continue;
                }
                let (own, other) = (end.shape(), passed.shape());
                let is_apart = !end.is_high() && bounds[other].low[axis] >= bounds[own].high[axis];
                if own == other || is_apart || !crosses(own, other) {
                    continue;
                }
                changes.push(if end.is_high() { Change::Lost(own, other) } else { Change::Met(own, other) });
            }
            ends[place] = Placed::at(value, end);
            has_moved |= place != index;
        }
        if has_moved {
            line.find_places();
        }
        self.axes[axis] = line;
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
        let ends_of = |shape: &usize| [false, true].map(|is_high| End::of(*shape, is_high));
        // The engine sorts all three axes with one sorter, so ties keep the order of the axis before.
        let mut ends: Vec<End> = created.iter().flat_map(ends_of).collect();
        for (axis, line) in self.axes.iter_mut().enumerate() {
            ends.sort_by_key(|end| end.value(bounds, axis));
            line.insert(&ends, bounds, axis);
        }
        let ends = self.axes[0].ends.iter().map(|placed| placed.end());
        let lows = ends.filter(|end| !end.is_high()).map(End::shape);
        let (new, old): (Vec<usize>, Vec<usize>) =
            lows.filter(|shape| *shape < bounds.len()).partition(|shape| created.contains(shape));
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
        for (index, placed) in self.ends.iter().enumerate().take(last).skip(1) {
            let end = placed.end();
            self.places[end.shape()][usize::from(end.is_high())] = index as u32;
        }
    }

    fn remove(&mut self, shapes: &[usize]) {
        if shapes.is_empty() {
            return;
        }
        self.ends.retain(|placed| !shapes.contains(&placed.end().shape()));
        self.find_places();
    }

    fn insert(&mut self, sorted: &[End], bounds: &[Bounds], axis: usize) {
        let mut new: Vec<Placed> = sorted.iter().map(|end| Placed::at(end.value(bounds, axis), *end)).collect();
        let mut old = std::mem::take(&mut self.ends);
        let mut merged = Vec::with_capacity(old.len() + new.len());
        merged.extend(old.pop());
        while let Some(next) = new.last() {
            let value = next.value();
            let fits =
                |below: &Placed| if next.end().is_high() { below.value() <= value } else { below.value() < value };
            let next = if old.last().is_none_or(fits) { new.pop() } else { old.pop() };
            merged.extend(next);
        }
        merged.extend(old.into_iter().rev());
        merged.reverse();
        self.ends = merged;
        self.places.resize(bounds.len(), [0, 0]);
        self.find_places();
    }
}

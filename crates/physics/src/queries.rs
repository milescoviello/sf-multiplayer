use std::collections::BTreeMap;

use crate::casts::{Hit, ray, thick_ray};
use crate::math::{Transform, Vec3, vec3};
use crate::newcomers::Newcomers;
use crate::pool::{Handles, Pool};
use crate::population::ShapeId;
use crate::query_tree::{Span, Tree};
use crate::scene::{BodyId, Scene, Shape};
use crate::sse;

const STEPS_FOR_A_NEW_TREE: usize = 97;
const MARGIN: f32 = 0.01;
const ELSEWHERE: ShapeId = usize::MAX / 2;

#[derive(Clone, Copy, Debug)]
pub struct Cast {
    pub from: Vec3,
    pub along: Vec3,
    pub reach: f32,
    pub radius: f32,
}

#[derive(Clone, Debug)]
enum Growing {
    Planned(Tree),
    Started { tree: Tree, work: usize, steps: usize },
}

impl Growing {
    fn tree(&mut self) -> &mut Tree {
        match self {
            Self::Planned(tree) | Self::Started { tree, .. } => tree,
        }
    }
}

#[derive(Clone, Debug, Default)]
struct Index {
    pool: Pool,
    tree: Tree,
    growing: Option<Growing>,
    more_work: isize,
    has_changed: bool,
    needs_a_new_tree: bool,
    newcomers: Newcomers,
    new_since_it_grows: Handles,
    new_before_it_grew: Handles,
}

impl Index {
    fn add(&mut self, shape: ShapeId) {
        self.has_changed = true;
        let handle = self.pool.add(shape);
        self.needs_a_new_tree = true;
        self.new_since_it_grows.insert(handle);
        self.newcomers.add(shape);
    }

    fn update(&mut self, shape: ShapeId) {
        self.has_changed = true;
        self.needs_a_new_tree = true;
        if !self.tree.holds(shape) {
            self.newcomers.remove(shape);
            self.newcomers.add(shape);
        }
    }

    fn remove(&mut self, shape: ShapeId) {
        self.has_changed = true;
        if let Some(handle) = self.pool.remove(shape) {
            self.new_since_it_grows.remove(handle);
            self.new_before_it_grew.remove(handle);
        }
        self.needs_a_new_tree = true;
        self.tree.forget(shape);
        self.newcomers.remove(shape);
        if let Some(growing) = &mut self.growing {
            growing.tree().forget(shape);
        }
    }

    fn everything(&self, spans: &[Span]) -> Tree {
        Tree::of(
            self.pool.shapes().map(|shape| (Some(shape).filter(|shape| *shape < ELSEWHERE), span_at(spans, shape))),
        )
    }

    fn with_everything(&self, spans: &[Span]) -> Self {
        let planned = self.everything(spans);
        let mut tree = planned.clone();
        tree.grow(usize::MAX);
        let count = tree.len().cast_signed();
        let work = |more: isize| tree.work().saturating_add_signed(more * count);
        let is_tuned = |more: isize| work(more) == 0 || steps_to_grow(&planned, work(more)) >= STEPS_FOR_A_NEW_TREE;
        let mut more_work = 0;
        while !is_tuned(more_work) {
            more_work -= 1;
        }
        let growing = (count > 0).then_some(Growing::Planned(planned));
        Self { pool: self.pool.clone(), tree, growing, more_work, needs_a_new_tree: true, ..Self::default() }
    }

    fn is_ready_after_growing(&mut self, spans: &[Span]) -> bool {
        if !self.needs_a_new_tree || self.pool.is_empty() {
            return false;
        }
        self.has_changed = true;
        self.growing = Some(match self.growing.take() {
            None => {
                std::mem::swap(&mut self.new_before_it_grew, &mut self.new_since_it_grows);
                Growing::Planned(self.everything(spans))
            }
            Some(Growing::Planned(tree)) => {
                let work = self.expected_work(tree.len());
                Growing::Started { tree, work, steps: 0 }
            }
            Some(Growing::Started { mut tree, work, steps }) => {
                let is_ready = tree.is_grown();
                tree.grow(1 + work / STEPS_FOR_A_NEW_TREE);
                self.growing = Some(Growing::Started { tree, work, steps: steps + 1 });
                return is_ready;
            }
        });
        false
    }

    fn expected_work(&mut self, count: usize) -> usize {
        let guess = count.ilog2() as usize * count;
        let before = self.tree.work();
        let work = if guess <= before * 2 && guess >= before / 2 {
            before
        } else {
            self.more_work = 0;
            guess
        };
        work.saturating_add_signed(self.more_work * count.cast_signed())
    }

    fn commit(&mut self, spans: &[Span], is_ready: bool) {
        if !std::mem::take(&mut self.has_changed) {
            return;
        }
        if is_ready && let Some(Growing::Started { tree: grown, steps, .. }) = self.growing.take() {
            self.more_work += steps.cmp(&STEPS_FOR_A_NEW_TREE) as isize;
            self.tree = grown;
            for shape in self.new_before_it_grew.iter().filter_map(|handle| self.pool.shape(handle)) {
                self.newcomers.remove(shape);
            }
            self.new_before_it_grew.clear();
            self.needs_a_new_tree = !self.new_since_it_grows.is_empty();
        }
        self.tree.refit(spans);
        self.newcomers.sort(spans);
    }

    fn inside(&mut self, room: &Span, spans: &[Span]) -> Vec<ShapeId> {
        let mut found = self.tree.inside(room);
        found.extend(self.newcomers.all().filter(|shape| *shape < ELSEWHERE && spans[*shape].meets(room)));
        found
    }

    fn along_into(&mut self, cast: &Cast, spans: &[Span], found: &mut Vec<ShapeId>, waiting: &mut Vec<usize>) {
        let way = cast.way();
        self.tree.along_into(cast.along, &way, found, waiting);
        let newcomers = self.newcomers.along(cast.along);
        found.extend(newcomers.filter(|shape| *shape < ELSEWHERE && spans[*shape].meets(&way)));
    }
}

fn steps_to_grow(planned: &Tree, work: usize) -> usize {
    let mut tree = planned.clone();
    let mut steps = 1;
    while !tree.is_grown() {
        tree.grow(1 + work / STEPS_FOR_A_NEW_TREE);
        steps += 1;
    }
    steps
}

pub(crate) fn span_at(spans: &[Span], shape: ShapeId) -> Span {
    shape.checked_sub(ELSEWHERE).map_or_else(|| spans[shape], far_away)
}

fn far_away(place: usize) -> Span {
    const HALF: f32 = 0.5;
    let middle = vec3(4.0f32.mul_add(place as f32, 10_000.0), -10_000.0, 0.0);
    let half = vec3(HALF, HALF, HALF);
    Span { low: middle - half, high: middle + half }
}

impl Cast {
    fn way(&self) -> Span {
        let to = self.from + self.along * self.reach;
        let margin = vec3(self.radius, self.radius, self.radius) * (1.0 + MARGIN);
        Span { low: sse::min(self.from, to) - margin, high: sse::max(self.from, to) + margin }
    }

    fn meets(&self, shape: &Shape, place: &Transform, reach: f32) -> Option<Hit> {
        if self.radius > 0.0 {
            thick_ray(&shape.form, place, self.from, self.along, reach, self.radius)
        } else {
            ray(&shape.form, place, self.from, self.along, reach)
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Queries {
    still: Index,
    movable: Index,
    spans: Vec<Span>,
    placed: Vec<ShapeId>,
    owned: BTreeMap<BodyId, Vec<ShapeId>>,
    pub(crate) active: Vec<BodyId>,
}

impl Queries {
    fn index_of(&mut self, is_movable: bool) -> &mut Index {
        if is_movable { &mut self.movable } else { &mut self.still }
    }
}

impl Scene {
    fn span_of(&self, shape: ShapeId) -> Span {
        let shape = &self.shapes[shape];
        let place = shape.body.map_or(shape.place, |body| {
            let body = &self.bodies[body];
            let own = sse::relative(&body.center_in_body, &shape.place);
            Transform {
                position: sse::point(&body.center_to_world, own.position),
                rotation: sse::multiply(body.center_to_world.rotation, own.rotation),
            }
        });
        let Span { low, high } = shape.form.span(&place);
        let margin = (high - low) * 0.5 * MARGIN;
        Span { low: low - margin, high: high + margin }
    }

    pub(crate) fn index_a_shape(&mut self, shape: ShapeId) {
        if shape >= self.queries.spans.len() {
            self.queries.spans.resize(shape + 1, Span::NOTHING);
        }
        self.queries.spans[shape] = self.span_of(shape);
        let body = self.shapes[shape].body;
        if let Some(body) = body {
            self.queries.owned.entry(body).or_default().push(shape);
        }
        self.queries.index_of(body.is_some()).add(shape);
    }

    pub(crate) fn drop_a_shape(&mut self, shape: ShapeId) {
        let body = self.shapes[shape].body;
        self.queries.placed.retain(|placed| *placed != shape);
        self.queries.index_of(body.is_some()).remove(shape);
        if let Some(own) = body.and_then(|body| self.queries.owned.get_mut(&body))
            && let Some(place) = own.iter().position(|known| *known == shape)
        {
            own.swap_remove(place);
        }
    }

    pub fn shape_was_placed(&mut self, shape: ShapeId) {
        if !self.queries.placed.contains(&shape) {
            self.queries.placed.push(shape);
        }
    }

    pub fn body_was_placed(&mut self, body: BodyId) {
        for shape in self.queries.owned.get(&body).cloned().unwrap_or_default() {
            self.shape_was_placed(shape);
        }
    }

    fn update_a_shape(&mut self, shape: ShapeId) {
        self.queries.spans[shape] = self.span_of(shape);
        self.queries.index_of(self.shapes[shape].body.is_some()).update(shape);
    }

    pub fn update_who_was_placed(&mut self) {
        for shape in std::mem::take(&mut self.queries.placed) {
            self.update_a_shape(shape);
        }
    }

    /// A program that records the game puts bodies of its own far away from everything. No cast meets them, but they
    /// decide when the engine has a new tree.
    pub fn add_shapes_elsewhere(&mut self, count: usize) {
        (ELSEWHERE..ELSEWHERE + count).for_each(|shape| self.queries.movable.add(shape));
    }

    pub fn say_the_tree_of_still_shapes_took(&mut self, work: usize, more_work: isize) {
        self.queries.still.tree.say_it_took(work);
        self.queries.still.more_work = more_work;
    }

    pub fn index_after_a_step(&mut self) {
        let mut active = std::mem::take(&mut self.queries.active);
        let is_awake = |body: BodyId| {
            let rests = if self.bodies[body].is_kinematic {
                !self.settling.contains_key(&body)
            } else {
                self.bodies[body].sleep.asleep
            };
            self.is_here(body) && !rests
        };
        let mut at = 0;
        while at < active.len() {
            if is_awake(active[at]) {
                at += 1;
            } else {
                active.swap_remove(at);
            }
        }
        let mut is_new = vec![true; self.bodies.len()];
        for body in &active {
            is_new[*body] = false;
        }
        active.extend((0..self.bodies.len()).filter(|body| is_new[*body] && is_awake(*body)));
        let moved = active.iter().filter_map(|body| self.queries.owned.get(body)).flatten().copied();
        let moved: Vec<ShapeId> = moved.filter(|shape| !self.queries.placed.contains(shape)).collect();
        self.queries.active = active;
        for shape in moved {
            self.update_a_shape(shape);
        }
        self.update_who_was_placed();
        let Queries { still, movable, spans, .. } = &mut self.queries;
        for index in [still, movable] {
            let is_ready = index.is_ready_after_growing(spans);
            index.commit(spans, is_ready);
        }
    }

    pub fn index_everything(&mut self) {
        let Queries { still, movable, spans, .. } = &mut self.queries;
        for index in [still, movable] {
            *index = index.with_everything(spans);
        }
    }

    pub fn near(&mut self, at: Vec3, radius: f32) -> Vec<ShapeId> {
        self.update_who_was_placed();
        let around = vec3(radius, radius, radius) * (1.0 + MARGIN);
        let room = Span { low: at - around, high: at + around };
        let Queries { still, movable, spans, .. } = &mut self.queries;
        let mut found = Vec::new();
        for index in [still, movable] {
            index.commit(spans, false);
            found.extend(index.inside(&room, spans));
        }
        found.retain(|shape| !self.shapes[*shape].is_trigger);
        found
    }

    pub fn nearest(&mut self, cast: &Cast, counts: impl Fn(&Shape) -> bool) -> Option<(ShapeId, Hit)> {
        let mut nearest = None;
        self.nearest_many(std::slice::from_ref(cast), counts, |_, hit| nearest = hit);
        nearest
    }

    pub fn all_in_the_way(&mut self, cast: &Cast, counts: impl Fn(&Shape) -> bool) -> Vec<(ShapeId, Hit)> {
        self.update_who_was_placed();
        let Queries { still, movable, spans, .. } = &mut self.queries;
        let (mut found, mut waiting, mut hits) = (Vec::new(), Vec::new(), Vec::new());
        for index in [still, movable] {
            index.commit(spans, false);
            index.along_into(cast, spans, &mut found, &mut waiting);
            for id in found.iter().copied().filter(|id| !self.shapes[*id].is_trigger && counts(&self.shapes[*id])) {
                let shape = &self.shapes[id];
                let place = shape.body.map_or(shape.place, |body| self.bodies[body].pose().child(&shape.place));
                hits.extend(cast.meets(shape, &place, cast.reach).map(|hit| (id, hit)));
            }
        }
        hits
    }

    pub fn nearest_many(
        &mut self,
        casts: &[Cast],
        counts: impl Fn(&Shape) -> bool,
        mut visit: impl FnMut(usize, Option<(ShapeId, Hit)>),
    ) {
        self.update_who_was_placed();
        let Queries { still, movable, spans, .. } = &mut self.queries;
        for index in [&mut *still, &mut *movable] {
            index.commit(spans, false);
        }
        let mut found = Vec::new();
        let mut waiting = Vec::new();
        for (cast_index, cast) in casts.iter().enumerate() {
            let mut nearest: Option<(ShapeId, Hit)> = None;
            for index in [&mut *still, &mut *movable] {
                index.along_into(cast, spans, &mut found, &mut waiting);
                for id in found.iter().copied() {
                    let shape = &self.shapes[id];
                    if shape.is_trigger || !counts(shape) {
                        continue;
                    }
                    let place = shape.body.map_or(shape.place, |body| self.bodies[body].pose().child(&shape.place));
                    let reach = nearest.map_or(cast.reach, |(_, hit)| hit.distance);
                    nearest = cast.meets(shape, &place, reach).map(|hit| (id, hit)).or(nearest);
                }
            }
            visit(cast_index, nearest);
        }
    }
}

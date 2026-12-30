use crate::math::{Vec3, vec3};
use crate::population::ShapeId;
use crate::queries::span_at;
use crate::query_tree::Span;
use crate::sse;

const MOST_LOOSE: usize = 16;
const SORTED_ALONG_THE_WAY_FROM: usize = 16;
const LEVELS: usize = 3;
const ACROSS: usize = 4;
const WAYS: usize = 8;

/// The engine puts new shapes here until the next tree is grown. Shapes that move are taken out and put in again, so
/// their order changes in every step.
#[derive(Clone, Debug, Default)]
pub struct Newcomers {
    settled: Vec<ShapeId>,
    is_sorted: bool,
    sorted: Sorted,
    loose: Vec<ShapeId>,
}

#[derive(Clone, Debug, Default)]
struct Sorted {
    settled: Vec<(ShapeId, Span)>,
    gone: Vec<ShapeId>,
    ways: [Option<Vec<ShapeId>>; WAYS],
    unordered: Option<Vec<ShapeId>>,
}

#[derive(Clone, Copy, Debug)]
struct Item {
    shape: ShapeId,
    middle: Vec3,
    half: Vec3,
}

impl Item {
    fn span(&self) -> Span {
        Span { low: self.middle - self.half, high: self.middle + self.half }
    }
}

impl Newcomers {
    pub fn add(&mut self, shape: ShapeId) {
        if self.is_sorted {
            if self.loose.len() < MOST_LOOSE {
                self.loose.push(shape);
                return;
            }
            self.settled.append(&mut self.loose);
            self.is_sorted = false;
        }
        self.settled.push(shape);
    }

    pub fn remove(&mut self, shape: ShapeId) {
        if let Some(place) = self.settled.iter().position(|known| *known == shape) {
            self.settled.swap_remove(place);
            self.sorted.remove(shape);
        } else if let Some(place) = self.loose.iter().position(|known| *known == shape) {
            self.loose.swap_remove(place);
        }
    }

    pub fn sort(&mut self, spans: &[Span]) {
        if std::mem::replace(&mut self.is_sorted, true) {
            return;
        }
        self.sorted.gone.clear();
        (self.sorted.ways, self.sorted.unordered) = Default::default();
        self.sorted.settled.clear();
        self.sorted.settled.extend(self.settled.iter().map(|shape| (*shape, span_at(spans, *shape))));
    }

    pub fn all(&mut self) -> impl Iterator<Item = ShapeId> {
        self.loose.iter().chain(self.sorted.unordered()).copied()
    }

    pub fn along(&mut self, along: Vec3) -> impl Iterator<Item = ShapeId> {
        let [x, y, z] = along.to_array().map(|part| usize::from(part.is_sign_negative()));
        self.loose.iter().chain(self.sorted.along(z | y << 1 | x << 2)).copied()
    }
}

impl Sorted {
    fn remove(&mut self, shape: ShapeId) {
        self.gone.push(shape);
        for order in self.ways.iter_mut().chain([&mut self.unordered]).flatten() {
            order.retain(|known| *known != shape);
        }
    }

    fn along(&mut self, way: usize) -> &[ShapeId] {
        let way = if self.settled.len() < SORTED_ALONG_THE_WAY_FROM { 0 } else { way };
        if self.ways[way].is_none() {
            self.ways[way] = Some(self.laid_out(Some(direction(way))));
        }
        self.ways[way].as_deref().unwrap_or_default()
    }

    fn unordered(&mut self) -> &[ShapeId] {
        if self.unordered.is_none() {
            self.unordered = Some(self.laid_out(None));
        }
        self.unordered.as_deref().unwrap_or_default()
    }

    fn laid_out(&self, way: Option<Vec3>) -> Vec<ShapeId> {
        let around = self.settled.iter().fold(Span::NOTHING, |around, (_, span)| around.with(*span));
        let extents = (around.high - around.low) * 0.5;
        let axis = if extents.y.abs() < extents.z.abs() { 1 } else { 2 };
        let mut settled = self.settled.clone();
        settled.sort_by(|(_, one), (_, other)| one.low[axis].total_cmp(&other.low[axis]));
        let item = |(shape, Span { low, high })| Item { shape, middle: (high + low) * 0.5, half: (high - low) * 0.5 };
        let items: Vec<Item> = settled.into_iter().map(item).collect();
        let whole = Bucket { middle: (around.high + around.low) * 0.5, is_across: false };
        let mut found = Vec::with_capacity(items.len());
        lay_out(&items, whole, LEVELS, 3 - axis, way, &mut found);
        found.retain(|shape| !self.gone.contains(shape));
        found
    }
}

fn direction(way: usize) -> Vec3 {
    let part = |bit: usize| if way >> bit & 1 == 1 { -1.0 } else { 1.0 };
    sse::normalized(vec3(part(2), part(1), part(0)))
}

#[derive(Clone, Copy)]
struct Bucket {
    middle: Vec3,
    is_across: bool,
}

fn bucket_of(span: &Span, bucket: &Bucket, other_axis: usize) -> usize {
    let side = |axis: usize| [span.high[axis] < bucket.middle[axis], span.low[axis] > bucket.middle[axis]];
    let ([is_left, is_right], [is_above, is_below]) = (side(0), side(other_axis));
    if bucket.is_across {
        let sides = [is_left, is_right, is_below, is_above];
        return sides.into_iter().position(|is_there| is_there).unwrap_or(ACROSS);
    }
    let sides = [is_above && is_left, is_above && is_right, is_below && is_left, is_below && is_right];
    sides.into_iter().position(|is_there| is_there).unwrap_or(ACROSS)
}

fn lay_out(
    items: &[Item],
    bucket: Bucket,
    levels: usize,
    other_axis: usize,
    way: Option<Vec3>,
    found: &mut Vec<ShapeId>,
) {
    if levels == 0 {
        found.extend(items.iter().map(|item| item.shape));
        return;
    }
    let mut buckets: [(Vec<Item>, Span); 5] = std::array::from_fn(|_| (vec![], Span::NOTHING));
    for item in items {
        let span = item.span();
        let (own, around) = &mut buckets[bucket_of(&span, &bucket, other_axis)];
        own.push(*item);
        *around = around.with(span);
    }
    let mut order = [0, 1, 2, 3, 4];
    if let Some(way) = way.filter(|_| items.len() >= SORTED_ALONG_THE_WAY_FROM) {
        order.sort_by_key(|index| {
            let (own, around) = &buckets[*index];
            let far = if own.is_empty() { f32::MAX } else { sse::dot(around.middle(), way) };
            far.to_bits() & 0x7fff_fff8 | *index as u32
        });
    }
    for index in order {
        let (own, around) = &buckets[index];
        let next = Bucket { middle: around.middle(), is_across: index == ACROSS };
        lay_out(own, next, levels - 1, other_axis, way, found);
    }
}

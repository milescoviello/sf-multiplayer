use crate::math::{Vec3, vec3};
use crate::population::ShapeId;
use crate::query_tree::Span;
use crate::sse;

const MOST_LOOSE: usize = 16;
const SORTED_ALONG_THE_WAY_FROM: usize = 16;
const LEVELS: usize = 3;
const ACROSS: usize = 4;

/// The engine puts new shapes here until the next tree is grown. Shapes that move are taken out and put in again, so
/// their order changes in every step.
#[derive(Clone, Debug, Default)]
pub struct Newcomers {
    settled: Vec<ShapeId>,
    is_sorted: bool,
    sorted: Vec<Vec<ShapeId>>,
    loose: Vec<ShapeId>,
}

#[derive(Clone, Copy)]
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
            for order in &mut self.sorted {
                order.retain(|known| *known != shape);
            }
        } else if let Some(place) = self.loose.iter().position(|known| *known == shape) {
            self.loose.swap_remove(place);
        }
    }

    pub fn sort(&mut self, spans: &[Span]) {
        if std::mem::replace(&mut self.is_sorted, true) {
            return;
        }
        let around = self.settled.iter().fold(Span::NOTHING, |around, shape| around.with(spans[*shape]));
        let extents = (around.high - around.low) * 0.5;
        let axis = if extents.y.abs() < extents.z.abs() { 1 } else { 2 };
        let mut shapes = self.settled.clone();
        shapes.sort_by(|one, other| spans[*one].low[axis].total_cmp(&spans[*other].low[axis]));
        let item = |shape: ShapeId| {
            let Span { low, high } = spans[shape];
            Item { shape, middle: (high + low) * 0.5, half: (high - low) * 0.5 }
        };
        let items: Vec<Item> = shapes.into_iter().map(item).collect();
        let ways = if items.len() < SORTED_ALONG_THE_WAY_FROM { 1 } else { 8 };
        let middle = (around.high + around.low) * 0.5;
        self.sorted = (0..ways)
            .map(|way| {
                let mut found = Vec::new();
                lay_out(&items, Bucket { middle, is_across: false }, LEVELS, 3 - axis, direction(way), &mut found);
                found
            })
            .collect();
    }

    pub fn along(&self, along: Vec3) -> impl Iterator<Item = ShapeId> {
        let [x, y, z] = along.to_array().map(|part| usize::from(part.is_sign_negative()));
        let sorted = self.sorted.get(z | y << 1 | x << 2).or(self.sorted.first());
        self.loose.iter().chain(sorted.into_iter().flatten()).copied()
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

fn lay_out(items: &[Item], bucket: Bucket, levels: usize, other_axis: usize, way: Vec3, found: &mut Vec<ShapeId>) {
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
    if items.len() >= SORTED_ALONG_THE_WAY_FROM {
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

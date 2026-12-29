use std::collections::VecDeque;

use crate::math::{Vec3, vec3};
use crate::population::ShapeId;
use crate::sse;

#[derive(Clone, Copy, Debug)]
pub struct Span {
    pub low: Vec3,
    pub high: Vec3,
}

impl Span {
    pub const NOTHING: Self =
        Self { low: vec3(f32::MAX, f32::MAX, f32::MAX), high: vec3(-f32::MAX, -f32::MAX, -f32::MAX) };

    pub fn with(self, other: Self) -> Self {
        Self { low: sse::min(self.low, other.low), high: sse::max(self.high, other.high) }
    }

    pub fn middle(self) -> Vec3 {
        (self.high + self.low) * 0.5
    }

    pub fn meets(&self, other: &Self) -> bool {
        (0..3).all(|axis| self.low[axis] <= other.high[axis] && other.low[axis] <= self.high[axis])
    }
}

#[derive(Clone, Copy, Debug)]
struct Node {
    first: usize,
    count: usize,
    children: Option<usize>,
    around: Span,
}

#[derive(Clone, Debug)]
pub struct Tree {
    shapes: Vec<Option<ShapeId>>,
    is_held: Vec<bool>,
    spans: Vec<Span>,
    order: Vec<usize>,
    nodes: Vec<Node>,
    unsplit: VecDeque<usize>,
    work: usize,
}

impl Default for Tree {
    fn default() -> Self {
        Self::of(std::iter::empty())
    }
}

impl Tree {
    pub fn of(shapes: impl Iterator<Item = (Option<ShapeId>, Span)>) -> Self {
        let (shapes, spans): (Vec<_>, Vec<_>) = shapes.unzip();
        let count = shapes.len();
        let root = Node { first: 0, count, children: None, around: Span::NOTHING };
        let mut is_held = vec![false; shapes.iter().flatten().max().map_or(0, |last| last + 1)];
        shapes.iter().flatten().for_each(|shape: &ShapeId| is_held[*shape] = true);
        Self {
            shapes,
            is_held,
            spans,
            order: (0..count).collect(),
            nodes: vec![root],
            unsplit: VecDeque::from([0]),
            work: 0,
        }
    }

    pub fn len(&self) -> usize {
        self.shapes.len()
    }

    pub fn work(&self) -> usize {
        self.work
    }

    pub fn is_grown(&self) -> bool {
        self.unsplit.is_empty()
    }

    pub fn grow(&mut self, least: usize) {
        let before = self.work;
        while self.work - before < least {
            let Some(node) = self.unsplit.pop_front() else { return };
            self.work += self.nodes[node].count;
            self.split(node);
        }
    }

    fn split(&mut self, node: usize) {
        let Node { first, count, .. } = self.nodes[node];
        let own = &self.order[first..first + count];
        let around = own.iter().fold(Span::NOTHING, |around, shape| around.with(self.spans[*shape]));
        self.nodes[node].around = around;
        if count < 2 {
            return;
        }
        let middles = || own.iter().map(|shape| self.spans[*shape].middle());
        let mean = middles().fold(Vec3::ZERO, |sum, middle| sum + middle) * (1.0 / count as f32);
        let spread = middles().fold(Vec3::ZERO, |sum, middle| {
            let off = middle - mean;
            sum + off.multiply(off)
        }) * (1.0 / (count - 1) as f32);
        let widest = usize::from(spread.y > spread.x);
        let axis = if spread.z > spread[widest] { 2 } else { widest };
        let border = around.middle()[axis];
        let mut beyond = 0;
        for at in first..first + count {
            if self.spans[self.order[at]].middle()[axis] > border {
                self.order.swap(at, first + beyond);
                beyond += 1;
            }
        }
        if beyond == 0 || beyond == count {
            beyond = count / 2;
        }
        let children = self.nodes.len();
        self.nodes[node].children = Some(children);
        for (first, count) in [(first, beyond), (first + beyond, count - beyond)] {
            self.nodes.push(Node { first, count, children: None, around: Span::NOTHING });
        }
        self.unsplit.extend([children, children + 1]);
    }

    pub fn forget(&mut self, shape: ShapeId) {
        if !self.holds(shape) {
            return;
        }
        self.is_held[shape] = false;
        for known in self.shapes.iter_mut().filter(|known| **known == Some(shape)) {
            *known = None;
        }
    }

    fn shape_at(&self, leaf: &Node) -> Option<ShapeId> {
        self.order.get(leaf.first).and_then(|index| self.shapes[*index])
    }

    pub fn holds(&self, shape: ShapeId) -> bool {
        self.is_held.get(shape).is_some_and(|is_held| *is_held)
    }

    pub fn refit(&mut self, spans: &[Span]) {
        for node in (0..self.nodes.len()).rev() {
            let children = self.nodes[node].children;
            self.nodes[node].around = match children {
                Some(children) => self.nodes[children].around.with(self.nodes[children + 1].around),
                None => self.shape_at(&self.nodes[node]).map_or(Span::NOTHING, |shape| spans[shape]),
            };
        }
    }

    pub fn inside(&self, room: &Span) -> Vec<ShapeId> {
        let mut found = Vec::new();
        let mut waiting = vec![0];
        while let Some(node) = waiting.pop() {
            let node = &self.nodes[node];
            if !node.around.meets(room) {
                continue;
            }
            match node.children {
                Some(near) => waiting.extend([near + 1, near]),
                None => found.extend(self.shape_at(node)),
            }
        }
        found
    }

    pub fn along(&self, along: Vec3, way: &Span) -> Vec<ShapeId> {
        let mut found = Vec::new();
        let mut waiting = vec![0];
        self.along_into(along, way, &mut found, &mut waiting);
        found
    }

    pub(crate) fn along_into(&self, along: Vec3, way: &Span, found: &mut Vec<ShapeId>, waiting: &mut Vec<usize>) {
        found.clear();
        waiting.clear();
        waiting.push(0);
        while let Some(node) = waiting.pop() {
            let node = &self.nodes[node];
            if !node.around.meets(way) {
                continue;
            }
            if let Some(near) = node.children {
                let [one, other] = [near, near + 1].map(|child| self.nodes[child].around.middle());
                let is_beyond = sse::dot(other - one, along) > 0.0;
                waiting.extend(if is_beyond { [near + 1, near] } else { [near, near + 1] });
            } else {
                found.extend(self.shape_at(node));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Span, Tree};
    use crate::math::{Vec3, vec3};

    fn span(z: f32) -> Span {
        let half = vec3(0.5, 0.5, 0.5);
        Span { low: vec3(0.0, 0.0, z) - half, high: vec3(0.0, 0.0, z) + half }
    }

    #[test]
    fn what_is_near_comes_in_the_order_of_the_tree() {
        let mut tree = Tree::of([-5.0, 0.0, 5.0].map(span).into_iter().enumerate().map(|(id, span)| (Some(id), span)));
        tree.grow(usize::MAX);
        let everything = Span { low: Vec3::ZERO - vec3(9.0, 9.0, 9.0), high: vec3(9.0, 9.0, 9.0) };
        assert_eq!(tree.inside(&everything), [2, 1, 0]);
        assert_eq!(tree.inside(&span(4.5)), [2]);
    }
}

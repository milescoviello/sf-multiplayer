use crate::gjk::{Convex, Nearest, WarmStart, corner_of, ids_of};
use crate::math::{Quat, Vec3, vec3};
use crate::simplex;
use crate::sse;

const MOST_CORNERS: usize = 64;
const MOST_FACETS: usize = 64;
const CLOSE_ENOUGH: f32 = 0.1;
const NEXT: [usize; 3] = [1, 2, 0];
const THIRD_OF_A_TURN: (f32, f32) = (0.866_025_4, -0.5);

#[derive(Clone, Copy)]
struct Edge {
    facet: usize,
    side: usize,
}

#[derive(Clone)]
struct Facet {
    corners: [usize; 3],
    beyond: [Edge; 3],
    normal: Vec3,
    distance: f32,
    is_gone: bool,
    is_queued: bool,
}

#[derive(Default)]
struct Shell {
    on_a: Vec<Vec3>,
    on_b: Vec<Vec3>,
    facets: Vec<Facet>,
    queue: Vec<usize>,
    released: usize,
    released_later: usize,
}

/// The search for a distance ends on shapes that are cut smaller. The engine walks on from there on the whole shapes.
pub fn deepest_of_whole(
    a: &(impl Convex + ?Sized),
    b: &(impl Convex + ?Sized),
    start: &[[usize; 2]],
) -> Option<(Nearest, bool)> {
    deepest(a, b, &around_the_origin(a, b, start))
}

fn around_the_origin(a: &(impl Convex + ?Sized), b: &(impl Convex + ?Sized), start: &[[usize; 2]]) -> WarmStart {
    let least = a.least_margin().min(b.least_margin()) * CLOSE_ENOUGH;
    let mut corners: Vec<_> = start.iter().map(|ids| corner_of(a.corner(ids[0]), b.corner(ids[1]), *ids)).collect();
    let mut before = f32::MAX;
    loop {
        let closest = simplex::nearest(&mut corners);
        let squared = sse::dot(closest, closest);
        if least * least >= squared || squared >= before {
            return ids_of(&corners);
        }
        before = squared;
        let (on_a, on_b) = (a.support(-closest), b.support(closest));
        corners.push(corner_of(on_a.point, on_b.point, [on_a.id, on_b.id]));
    }
}

pub fn deepest(
    a: &(impl Convex + ?Sized),
    b: &(impl Convex + ?Sized),
    start: &[[usize; 2]],
) -> Option<(Nearest, bool)> {
    let mut shell = Shell::default();
    for ids in start {
        shell.on_a.push(a.corner(ids[0]));
        shell.on_b.push(b.corner(ids[1]));
    }
    if !shell.close(a, b) {
        return None;
    }
    let tolerance = a.least_margin().min(b.least_margin()) * CLOSE_ENOUGH;
    let mut bound = f32::MAX;
    let mut best = shell.queue[0];
    loop {
        shell.released += std::mem::take(&mut shell.released_later);
        let nearest = shell.pop();
        shell.facets[nearest].is_queued = false;
        if !shell.facets[nearest].is_gone {
            best = nearest;
            let Facet { normal, distance, .. } = shell.facets[nearest];
            let (on_a, on_b) = (a.support(normal).point, b.support(-normal).point);
            let corner = on_a - on_b;
            let reached = sse::dot(corner, normal);
            if reached >= 0.0 {
                bound = bound.min(reached);
            }
            if tolerance >= (bound - distance).abs() {
                return Some((shell.nearest(nearest), true));
            }
            let gained = reached - distance;
            if f32::EPSILON > gained {
                return Some((shell.nearest(nearest), false));
            }
            shell.on_a.push(on_a);
            shell.on_b.push(on_b);
            let edges = shell.outline(nearest, corner);
            let free = MOST_FACETS - (shell.facets.len() - shell.released);
            if edges.is_empty() || edges.len() > free || !shell.cover(&edges, [distance, bound]) {
                return Some((shell.nearest(nearest), false));
            }
        }
        shell.released += 1;
        let Some(next) = shell.queue.first() else { return Some((shell.nearest(nearest), false)) };
        if shell.facets[*next].distance > bound {
            return Some((shell.nearest(best), true));
        }
        if shell.on_a.len() == MOST_CORNERS {
            return Some((shell.nearest(nearest), false));
        }
    }
}

impl Shell {
    fn corner(&self, index: usize) -> Vec3 {
        self.on_a[index] - self.on_b[index]
    }

    fn add_support(&mut self, a: &(impl Convex + ?Sized), b: &(impl Convex + ?Sized), direction: Vec3) {
        self.on_a.push(a.support(-direction).point);
        self.on_b.push(b.support(direction).point);
    }

    fn close(&mut self, a: &(impl Convex + ?Sized), b: &(impl Convex + ?Sized)) -> bool {
        if self.on_a.len() == 1 {
            self.add_support(a, b, vec3(1.0, 0.0, 0.0));
        }
        if self.on_a.len() == 2 {
            self.surround_segment(a, b);
        }
        if self.on_a.len() == 3 {
            self.close_triangle();
        } else {
            self.close_tetrahedron();
        }
        !self.queue.is_empty()
    }

    fn surround_segment(&mut self, a: &(impl Convex + ?Sized), b: &(impl Convex + ?Sized)) {
        let along = sse::normalized(self.corner(0) - self.corner(1));
        let length = sse::dot(along, along);
        let mut direction = along.cross(sse::normalized(vec3(length, length, length).cross(along)));
        let (sine, cosine) = THIRD_OF_A_TURN;
        let axis = along * sine;
        let turn = Quat { x: axis.x, y: axis.y, z: axis.z, w: cosine };
        self.on_a.clear();
        self.on_b.clear();
        for _ in 0..3 {
            self.add_support(a, b, direction);
            direction = sse::normalized(sse::rotate(turn, direction));
        }
    }

    fn close_triangle(&mut self) {
        let [one, other] = [[0, 1, 2], [1, 0, 2]].map(|corners| self.add(corners, [-f32::MAX, f32::MAX]));
        for (side, across) in [(0, 0), (1, 2), (2, 1)] {
            self.link(Edge { facet: one, side }, Edge { facet: other, side: across });
        }
    }

    fn close_tetrahedron(&mut self) {
        let first = [0, 1, 2].map(|index| self.corner(index));
        if 0.0 > sse::dot(sse::normalized(normal_of(first)), first[0]) {
            self.on_a.swap(1, 2);
            self.on_b.swap(1, 2);
        }
        let faces =
            [[0, 1, 2], [0, 3, 1], [0, 2, 3], [1, 3, 2]].map(|corners| self.add(corners, [-f32::MAX, f32::MAX]));
        for ((f, side), (g, across)) in
            [((0, 0), (1, 2)), ((0, 1), (3, 2)), ((0, 2), (2, 0)), ((1, 0), (2, 2)), ((1, 1), (3, 0)), ((2, 1), (3, 1))]
        {
            self.link(Edge { facet: faces[f], side }, Edge { facet: faces[g], side: across });
        }
    }

    fn add(&mut self, corners: [usize; 3], [least, most]: [f32; 2]) -> usize {
        let points = corners.map(|index| self.corner(index));
        let normal = normal_of(points);
        let squared = sse::dot(normal, normal);
        let has_area = squared > f32::EPSILON;
        let normal = normal * (1.0 / if has_area { squared } else { 1.0 }.sqrt());
        let distance = sse::dot(normal, points[0]);
        let id = self.facets.len();
        let is_queued = has_area && (least..=most).contains(&distance);
        let nowhere = Edge { facet: id, side: 0 };
        self.facets.push(Facet { corners, beyond: [nowhere; 3], normal, distance, is_gone: false, is_queued });
        if is_queued {
            self.push(id);
        }
        id
    }

    fn link(&mut self, one: Edge, other: Edge) {
        self.facets[one.facet].beyond[one.side] = other;
        self.facets[other.facet].beyond[other.side] = one;
    }

    fn outline(&mut self, start: usize, corner: Vec3) -> Vec<Edge> {
        let mut found = Vec::new();
        self.facets[start].is_gone = true;
        for edge in self.facets[start].beyond {
            let mut open = vec![edge];
            while let Some(Edge { facet, side }) = open.pop() {
                if self.facets[facet].is_gone {
                    continue;
                }
                let above = sse::dot(self.facets[facet].normal, corner - self.corner(self.facets[facet].corners[0]));
                if 0.0 > above {
                    found.push(Edge { facet, side });
                    continue;
                }
                self.facets[facet].is_gone = true;
                let next = NEXT[side];
                open.push(self.facets[facet].beyond[NEXT[next]]);
                open.push(self.facets[facet].beyond[next]);
                if !self.facets[facet].is_queued {
                    self.released_later += 1;
                }
            }
        }
        found
    }

    fn cover(&mut self, edges: &[Edge], bounds: [f32; 2]) -> bool {
        let top = self.on_a.len() - 1;
        let mut new: Vec<usize> = Vec::with_capacity(edges.len());
        for edge in edges {
            let corners = self.facets[edge.facet].corners;
            let facet = self.add([corners[NEXT[edge.side]], corners[edge.side], top], bounds);
            self.link(Edge { facet, side: 0 }, *edge);
            if let Some(last) = new.last() {
                if self.facets[facet].corners[0] != self.facets[*last].corners[1] {
                    return false;
                }
                self.link(Edge { facet, side: 2 }, Edge { facet: *last, side: 1 });
            }
            new.push(facet);
        }
        if let (Some(first), Some(last)) = (new.first(), new.last()) {
            self.link(Edge { facet: *first, side: 2 }, Edge { facet: *last, side: 1 });
        }
        true
    }

    fn is_nearer(&self, one: usize, other: usize) -> bool {
        self.facets[one].distance < self.facets[other].distance
    }

    fn push(&mut self, facet: usize) {
        let mut at = self.queue.len();
        self.queue.push(facet);
        while at > 0 && self.is_nearer(facet, self.queue[(at - 1) / 2]) {
            self.queue[at] = self.queue[(at - 1) / 2];
            at = (at - 1) / 2;
        }
        self.queue[at] = facet;
    }

    fn pop(&mut self) -> usize {
        let nearest = self.queue[0];
        let last = self.queue[self.queue.len() - 1];
        self.queue.truncate(self.queue.len() - 1);
        let mut at = 0;
        while at * 2 + 1 < self.queue.len() {
            let mut child = at * 2 + 1;
            if child + 1 < self.queue.len() && self.is_nearer(self.queue[child + 1], self.queue[child]) {
                child += 1;
            }
            if self.is_nearer(last, self.queue[child]) {
                break;
            }
            self.queue[at] = self.queue[child];
            at = child;
        }
        if let Some(slot) = self.queue.get_mut(at) {
            *slot = last;
        }
        nearest
    }

    fn nearest(&self, facet: usize) -> Nearest {
        let Facet { corners, normal, distance, .. } = self.facets[facet];
        let [p0, p1, p2] = corners.map(|index| self.corner(index));
        let (v0, v1) = (p1 - p0, p2 - p0);
        let (d00, d01, d11) = (sse::dot(v0, v0), sse::dot(v0, v1), sse::dot(v1, v1));
        let (d0, d1) = (sse::dot(v0, p0), sse::dot(v1, p0));
        let inverse = 1.0 / (d11 * d00 - d01 * d01);
        let (share_1, share_2) = ((d1 * d01 - d0 * d11) * inverse, (d0 * d01 - d1 * d00) * inverse);
        let point = |of: &[Vec3]| {
            let [p0, p1, p2] = corners.map(|index| of[index]);
            ((p2 - p0) * share_2 + (p1 - p0) * share_1) + p0
        };
        Nearest { on_a: point(&self.on_a), on_b: point(&self.on_b), normal: -normal, depth: -distance }
    }
}

fn normal_of([p0, p1, p2]: [Vec3; 3]) -> Vec3 {
    let (one, other) = (p1 - p0, p2 - p0);
    let shorter = if sse::dot(other, other) < sse::dot(one, one) { other } else { one };
    shorter.cross(p2 - p1)
}

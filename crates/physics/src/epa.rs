use crate::gjk::{Convex, Nearest};
use crate::math::{Vec3, vec3};
use crate::sse;

const MOST_CORNERS: usize = 64;
const MOST_FACETS: usize = 64;
const MOST_EDGES: usize = 32;
const CLOSE_ENOUGH: f32 = 0.1;
const NEXT: [usize; 3] = [1, 2, 0];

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
    loop {
        shell.released += std::mem::take(&mut shell.released_later);
        let nearest = shell.pop();
        shell.facets[nearest].is_queued = false;
        if !shell.facets[nearest].is_gone {
            let Facet { normal, distance, .. } = shell.facets[nearest];
            let (on_a, on_b) = (a.support(normal).point, b.support(-normal).point);
            let corner = on_a - on_b;
            let reached = sse::dot(corner, normal);
            if tolerance >= (reached - distance).abs() {
                return Some((shell.nearest(nearest), true));
            }
            bound = bound.min(reached);
            shell.on_a.push(on_a);
            shell.on_b.push(on_b);
            let edges = shell.outline(nearest, corner);
            let free = MOST_FACETS - (shell.facets.len() - shell.released);
            if edges.is_empty() || edges.len() > MOST_EDGES || edges.len() > free {
                return Some((shell.nearest(nearest), false));
            }
            shell.cover(&edges, bound);
        }
        shell.released += 1;
        let goes_on = shell.queue.first().is_some_and(|next| bound > shell.facets[*next].distance);
        if !goes_on || shell.on_a.len() == MOST_CORNERS {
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
            if self.corner(0) == self.corner(1) {
                return false;
            }
        }
        if self.on_a.len() == 2 {
            let along = self.corner(1) - self.corner(0);
            let size = along.map(f32::abs);
            let axis = if size.x > size.y && size.z > size.y {
                vec3(0.0, 1.0, 0.0)
            } else if size.x > size.z {
                vec3(0.0, 0.0, 1.0)
            } else {
                vec3(1.0, 0.0, 0.0)
            };
            self.add_support(a, b, sse::normalized(axis.cross(along)));
        }
        if self.on_a.len() == 3 {
            self.close_triangle();
        } else {
            self.close_tetrahedron();
        }
        !self.queue.is_empty()
    }

    fn close_triangle(&mut self) {
        let [one, other] = [[0, 1, 2], [1, 0, 2]].map(|corners| self.add(corners, f32::MAX));
        for (side, across) in [(0, 0), (1, 2), (2, 1)] {
            self.link(Edge { facet: one, side }, Edge { facet: other, side: across });
        }
    }

    fn close_tetrahedron(&mut self) {
        let [p0, p1, p2, p3] = [0, 1, 2, 3].map(|index| self.corner(index));
        let normal = sse::normalized((p1 - p0).cross(p2 - p0));
        if sse::dot(normal, p3 - p0) > 0.0 {
            self.on_a.swap(1, 2);
            self.on_b.swap(1, 2);
        }
        let faces = [[0, 1, 2], [0, 3, 1], [0, 2, 3], [1, 3, 2]].map(|corners| self.add(corners, f32::MAX));
        for ((f, side), (g, across)) in
            [((0, 0), (1, 2)), ((0, 1), (3, 2)), ((0, 2), (2, 0)), ((1, 0), (2, 2)), ((1, 1), (3, 0)), ((2, 1), (3, 1))]
        {
            self.link(Edge { facet: faces[f], side }, Edge { facet: faces[g], side: across });
        }
    }

    fn add(&mut self, corners: [usize; 3], bound: f32) -> usize {
        let [p0, p1, p2] = corners.map(|index| self.corner(index));
        let normal = (p1 - p0).cross(p2 - p0);
        let squared = sse::dot(normal, normal);
        let has_area = squared > f32::EPSILON;
        let normal = normal * (1.0 / if has_area { squared } else { 1.0 }.sqrt());
        let distance = sse::dot(normal, p0);
        let id = self.facets.len();
        let is_queued = has_area && bound >= distance;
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

    fn cover(&mut self, edges: &[Edge], bound: f32) {
        let top = self.on_a.len() - 1;
        let mut first = None;
        let mut last = 0;
        for edge in edges {
            let corners = self.facets[edge.facet].corners;
            let new = self.add([corners[NEXT[edge.side]], corners[edge.side], top], bound);
            self.link(Edge { facet: new, side: 0 }, *edge);
            if first.is_some() {
                self.link(Edge { facet: new, side: 2 }, Edge { facet: last, side: 1 });
            }
            first = first.or(Some(new));
            last = new;
        }
        if let Some(first) = first {
            self.link(Edge { facet: first, side: 2 }, Edge { facet: last, side: 1 });
        }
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
        let [a0, a1, a2] = corners.map(|index| self.on_a[index]);
        let [p0, p1, p2] = corners.map(|index| self.corner(index));
        let (v0, v1) = (p1 - p0, p2 - p0);
        let closest = normal * distance;
        let v2 = closest - p0;
        let (d00, d01, d11) = (sse::dot(v0, v0), sse::dot(v0, v1), sse::dot(v1, v1));
        let (d20, d21) = (sse::dot(v2, v0), sse::dot(v2, v1));
        let area = d00 * d11 - d01 * d01;
        let inverse = if area > f32::EPSILON { 1.0 / area } else { 0.0 };
        let share_1 = (d11 * d20 - d01 * d21) * inverse;
        let share_2 = (d00 * d21 - d01 * d20) * inverse;
        let on_a = ((a1 - a0) * share_1 + (a2 - a0) * share_2) + a0;
        Nearest { on_a, on_b: on_a - closest, normal: -normal, depth: -distance }
    }
}

use std::ops::BitOr;
use std::rc::Rc;

use super::exception::{Exception, Result, says};
use super::math_util::{EPSILON, MathUtil};
use super::point_list::PointList;
use super::point2d_list::winding_order_of;
use super::polygon_operation_context::Side;
use super::split_complex_polygon_node::NodeRef;
use super::triangulation_util::LineRules;
use super::{
    Orientation, Point2D, Point2DList, PointRef, PolygonOperationContext, Rect2D, SplitComplexPolygonNode,
    TriangulationUtil, WindingOrderType,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PolyUnionError {
    #[default]
    None,
    NoIntersections,
    Poly1InsidePoly2,
    InfiniteLoop,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PolyOperation(pub u32);

impl PolyOperation {
    pub const NONE: Self = Self(0);
    pub const UNION: Self = Self(1);
    pub const INTERSECT: Self = Self(2);
    pub const SUBTRACT: Self = Self(4);

    pub fn has(self, operation: Self) -> bool {
        self.0 & operation.0 == operation.0
    }
}

impl BitOr for PolyOperation {
    type Output = Self;
    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

type WithBounds<'a> = (&'a [PointRef], &'a Rect2D);

pub struct PolygonUtil;

fn between(from: &Point2D, to: &Point2D) -> Point2D {
    Point2D::new(to.x() - from.x(), to.y() - from.y())
}

impl PolygonUtil {
    pub fn calculate_winding_order(l: &[PointRef]) -> WindingOrderType {
        winding_order_of(l)
    }

    pub fn polygons_are_same2d(poly1: &[PointRef], poly2: &[PointRef]) -> bool {
        let count = poly2.len();
        if poly1.len() != count {
            return false;
        }
        let is_near = |one: &Point2D, other: &Point2D| (one - other).magnitude_squared() < 0.0001;
        let Some(first) = (0..count).find(|index| is_near(&poly1[0], &poly2[*index])) else { return false };
        let is_far = |one: &Point2D, other: &Point2D| (one - other).magnitude_squared() >= 0.0001;
        let is_same = |place: &dyn Fn(usize) -> usize| {
            (1..count).all(|index| !is_far(&poly1[index], &poly2[place(index) % count]))
        };
        is_same(&|index| first + index) || is_same(&|index| first + count - index)
    }

    pub fn point_in_polygon2d(polygon: &[PointRef], p: &Point2D) -> bool {
        let [_, _, .., last] = polygon else { return false };
        let mut before = last;
        let mut was_above = before.y() >= p.y();
        let mut is_inside = false;
        for own in polygon {
            let is_above = own.y() >= p.y();
            let is_left = (own.y() - p.y()) * (before.x() - own.x()) >= (own.x() - p.x()) * (before.y() - own.y());
            if was_above != is_above && is_left == is_above {
                is_inside = !is_inside;
            }
            was_above = is_above;
            before = own;
        }
        is_inside
    }

    pub fn polygons_intersect2d((poly1, bounds1): WithBounds, (poly2, bounds2): WithBounds) -> bool {
        if poly1.len() < 3 || poly2.len() < 3 || !bounds1.intersects(bounds2) {
            return false;
        }
        let epsilon = MathUtil::max(MathUtil::min(bounds1.width(), bounds2.width()) * 0.001, EPSILON);
        let edge =
            |points: &[PointRef], index: usize| [points[index].clone(), points[(index + 1) % points.len()].clone()];
        (0..poly1.len()).any(|index| {
            let [start1, end1] = edge(poly1, index);
            (0..poly2.len()).any(|index| {
                let [start2, end2] = edge(poly2, index);
                TriangulationUtil::lines_intersect2d([&start1, &end1], [&start2, &end2], None, epsilon)
            })
        })
    }

    pub fn polygon_contains_polygon(one: WithBounds, two: WithBounds) -> bool {
        Self::polygon_contains_polygon_by(one, two, true)
    }

    pub fn polygon_contains_polygon_by(one: WithBounds, two: WithBounds, run_intersection_test: bool) -> bool {
        if one.0.len() < 3 || two.0.len() < 3 {
            return false;
        }
        let touches = || Self::polygons_are_same2d(one.0, two.0) || Self::polygons_intersect2d(one, two);
        !(run_intersection_test && touches()) && Self::point_in_polygon2d(one.0, &two.0[0])
    }

    pub fn clip_polygon_to_edge2d(
        edge_begin: &Point2D,
        edge_end: &Point2D,
        poly: &[PointRef],
    ) -> Option<Vec<PointRef>> {
        let [_, _, .., last] = poly else { return None };
        let mut clipped = Vec::new();
        let along = between(edge_begin, edge_end);
        let is_kept = |point: &Point2D| TriangulationUtil::orient2d(edge_begin, edge_end, point) == Orientation::Cw;
        let mut before = last;
        for own in poly {
            let crosses = is_kept(own) != is_kept(before);
            let crossing = Point2D::origin();
            let is_found = crosses
                && TriangulationUtil::rays_intersect2d(
                    [before, &between(before, own)],
                    [edge_begin, &along],
                    Some(&crossing),
                );
            if is_found {
                clipped.push(Rc::new(crossing));
            }
            if is_kept(own) && (is_found || !crosses) {
                clipped.push(own.clone());
            }
            before = own;
        }
        Some(clipped)
    }

    pub fn clip_polygon_to_polygon(poly: &[PointRef], clip_poly: &[PointRef]) -> Result<Option<Vec<PointRef>>> {
        let [_, _, .., last] = clip_poly else { return Ok(None) };
        if poly.len() < 3 {
            return Ok(None);
        }
        let mut clipped = poly.to_vec();
        let mut before = last;
        for own in clip_poly {
            let kept = Self::clip_polygon_to_edge2d(before, own, &clipped);
            clipped = kept.ok_or(Exception::ArgumentNull)?;
            before = own;
        }
        Ok(Some(clipped))
    }

    pub fn polygon_union(polygon1: &Point2DList, polygon2: &Point2DList) -> Result<(PolyUnionError, Point2DList)> {
        let mut ctx = PolygonOperationContext::default();
        ctx.init(PolyOperation::UNION, polygon1, polygon2)?;
        Self::polygon_union_internal(&mut ctx)?;
        Ok((ctx.error, ctx.union().clone()))
    }

    fn polygon_union_internal(ctx: &mut PolygonOperationContext) -> Result<()> {
        ctx.union();
        if ctx.starting_index.is_none() && ctx.error != PolyUnionError::None {
            if ctx.error == PolyUnionError::Poly1InsidePoly2 {
                let original = ctx.original_polygon2.clone().ok_or(Exception::NullReference)?;
                ctx.union().add_range(&original)?;
            }
            return Ok(());
        }
        let start = ctx.start()?;
        let mut on = Side::First;
        let mut index = ctx.starting_index.ok_or(Exception::ArgumentOutOfRange)?;
        let mut start_on_the_second = None;
        ctx.union().clear();
        loop {
            let point = ctx.polygon(on)?.item(index)?;
            ctx.union().add(point)?;
            if let Some(found) = ctx.other_way(&mut on, index, Point2DList::next_index, false)? {
                index = found;
                if on == Side::Second {
                    start_on_the_second.get_or_insert(found);
                }
            }
            index = ctx.polygon(on)?.next_index(index);
            let is_around = match on {
                Side::First => index == 0,
                Side::Second => start_on_the_second == Some(index),
            };
            if is_around || Rc::ptr_eq(&ctx.polygon(on)?.item(index)?, &start) || ctx.union().count() > ctx.most()? {
                break;
            }
        }
        if ctx.union().count() > ctx.most()? {
            ctx.error = PolyUnionError::InfiniteLoop;
        }
        Ok(())
    }

    pub fn polygon_intersect(polygon1: &Point2DList, polygon2: &Point2DList) -> Result<(PolyUnionError, Point2DList)> {
        let mut ctx = PolygonOperationContext::default();
        ctx.init(PolyOperation::INTERSECT, polygon1, polygon2)?;
        Self::polygon_intersect_internal(&mut ctx)?;
        Ok((ctx.error, ctx.intersect().clone()))
    }

    fn polygon_intersect_internal(ctx: &mut PolygonOperationContext) -> Result<()> {
        ctx.intersect();
        if ctx.starting_index.is_none() && ctx.error != PolyUnionError::None {
            if ctx.error == PolyUnionError::Poly1InsidePoly2 {
                let original = ctx.original_polygon2.clone().ok_or(Exception::NullReference)?;
                ctx.intersect().add_range(&original)?;
            }
            return Ok(());
        }
        let mut on = Side::First;
        let first = ctx.polygon(on)?;
        let crossing = &ctx.intersections()?.first().ok_or(Exception::ArgumentOutOfRange)?.intersection_point;
        let mut index = first.index_of(crossing).ok_or(Exception::ArgumentOutOfRange)?;
        let start = first.item(index)?;
        let start_on_the_first = index;
        let mut start_on_the_second = None;
        ctx.intersect().clear();
        loop {
            let point = ctx.polygon(on)?.item(index)?;
            if ctx.intersect().contains(&point) {
                break;
            }
            ctx.intersect().add(point)?;
            if let Some(found) = ctx.other_way(&mut on, index, Point2DList::next_index, true)? {
                index = found;
                if on == Side::Second {
                    start_on_the_second.get_or_insert(found);
                }
            }
            index = ctx.polygon(on)?.next_index(index);
            let is_around = match on {
                Side::First => index == start_on_the_first,
                Side::Second => start_on_the_second == Some(index),
            };
            if is_around
                || Rc::ptr_eq(&ctx.polygon(on)?.item(index)?, &start)
                || ctx.intersect().count() > ctx.most()?
            {
                break;
            }
        }
        if ctx.intersect().count() > ctx.most()? {
            ctx.error = PolyUnionError::InfiniteLoop;
        }
        Ok(())
    }

    pub fn polygon_subtract(polygon1: &Point2DList, polygon2: &Point2DList) -> Result<(PolyUnionError, Point2DList)> {
        let mut ctx = PolygonOperationContext::default();
        ctx.init(PolyOperation::SUBTRACT, polygon1, polygon2)?;
        Self::polygon_subtract_internal(&mut ctx)?;
        Ok((ctx.error, ctx.subtract().clone()))
    }

    pub fn polygon_subtract_internal(ctx: &mut PolygonOperationContext) -> Result<()> {
        ctx.subtract();
        if ctx.starting_index.is_none() && ctx.error != PolyUnionError::None {
            return Ok(());
        }
        let start = ctx.start()?;
        let mut on = Side::First;
        let mut index = ctx.starting_index.ok_or(Exception::ArgumentOutOfRange)?;
        let mut goes_on = true;
        ctx.subtract().clear();
        loop {
            let point = ctx.polygon(on)?.item(index)?;
            ctx.subtract().add(point)?;
            let beside = if goes_on { Point2DList::previous_index } else { Point2DList::next_index };
            if let Some(found) = ctx.other_way(&mut on, index, beside, goes_on)? {
                index = found;
                goes_on = !goes_on;
            }
            let own = ctx.polygon(on)?;
            index = if goes_on { own.next_index(index) } else { own.previous_index(index) };
            if Rc::ptr_eq(&own.item(index)?, &start) || ctx.subtract().count() > ctx.most()? {
                break;
            }
        }
        if ctx.subtract().count() > ctx.most()? {
            ctx.error = PolyUnionError::InfiniteLoop;
        }
        Ok(())
    }

    pub fn polygon_operation_on(
        operations: PolyOperation,
        polygon1: &Point2DList,
        polygon2: &Point2DList,
    ) -> Result<PolygonOperationContext> {
        let mut ctx = PolygonOperationContext::default();
        ctx.init(operations, polygon1, polygon2)?;
        Self::polygon_operation(&mut ctx)?;
        Ok(ctx)
    }

    pub fn polygon_operation(ctx: &mut PolygonOperationContext) -> Result<PolyUnionError> {
        if ctx.operations.has(PolyOperation::UNION) {
            Self::polygon_union_internal(ctx)?;
        }
        if ctx.operations.has(PolyOperation::INTERSECT) {
            Self::polygon_intersect_internal(ctx)?;
        }
        if ctx.operations.has(PolyOperation::SUBTRACT) {
            Self::polygon_subtract_internal(ctx)?;
        }
        Ok(ctx.error)
    }

    pub fn split_complex_polygon(verts: &Point2DList, epsilon: f64) -> Result<Vec<Point2DList>> {
        let mut graph = Graph::of(verts);
        while graph.split_a_crossing(epsilon)? {}
        graph.merge_near_nodes(epsilon)?;
        match graph.outline()? {
            Some(outline) => Self::split_complex_polygon_cleanup(&outline),
            None => Self::split_complex_polygon_cleanup(verts.points()),
        }
    }

    fn split_complex_polygon_cleanup(orig: &[PointRef]) -> Result<Vec<Point2DList>> {
        let mut parts = vec![Point2DList::of(orig)];
        let mut index = 0;
        while index < parts.len() {
            let mut count = parts[index].count();
            let mut start = 0;
            while start < count {
                let mut end = start + 1;
                while end < count {
                    let [one, other] = [parts[index].item(start)?, parts[index].item(end)?];
                    if one.equals_within(&other, parts[0].epsilon()) {
                        let length = end - start;
                        let mut part = Point2DList::default();
                        for at in start + 1..=end {
                            part.add(parts[index].item(at)?)?;
                        }
                        parts[index].remove_range(start + 1, length)?;
                        parts.push(part);
                        count -= length;
                        end = start + 1;
                    }
                    end += 1;
                }
                start += 1;
            }
            parts[index].simplify();
            index += 1;
        }
        Ok(parts)
    }
}

/// Nodes hold each other in circles, also those that `nodes` has lost.
struct Graph {
    nodes: Vec<NodeRef>,
    ever_made: Vec<NodeRef>,
}

impl Drop for Graph {
    fn drop(&mut self) {
        self.ever_made.iter().for_each(|node| node.clear_connections());
    }
}

fn connect(one: &NodeRef, other: &NodeRef) {
    one.add_connection(other);
    other.add_connection(one);
}

impl Graph {
    fn of(verts: &Point2DList) -> Self {
        let node = |point: &PointRef| SplitComplexPolygonNode::new(Rc::new(Point2D::copy_of(point)));
        let nodes: Vec<NodeRef> = verts.points().iter().map(node).collect();
        for (index, node) in nodes.iter().enumerate() {
            node.add_connection(&nodes[verts.next_index(index)]);
            node.add_connection(&nodes[verts.previous_index(index)]);
        }
        Self { ever_made: nodes.clone(), nodes }
    }

    fn split_a_crossing(&mut self, epsilon: f64) -> Result<bool> {
        for start in self.nodes.clone() {
            for to in 0..start.num_connected() {
                let end = start.item(to)?;
                for (index, other_start) in self.nodes.iter().enumerate() {
                    if Rc::ptr_eq(other_start, &start) || **other_start == *end {
                        continue;
                    }
                    for to in 0..other_start.num_connected() {
                        let other_end = other_start.item(to)?;
                        if *other_end == *end || *other_end == *start {
                            continue;
                        }
                        let first = [start.position()?, end.position()?];
                        let second = [other_start.position()?, other_end.position()?];
                        if let Some(crossing) = crossing_of(&first, &second, epsilon) {
                            let other_start = self.nodes[index].clone();
                            self.split_at(crossing, &[start, end, other_start, other_end], epsilon)?;
                            return Ok(true);
                        }
                    }
                }
            }
        }
        Ok(false)
    }

    fn split_at(&mut self, crossing: Point2D, ends: &[NodeRef; 4], epsilon: f64) -> Result<()> {
        let mut node = SplitComplexPolygonNode::new(Rc::new(crossing));
        if let Some(own) = self.nodes.iter().find(|own| ***own == *node) {
            node = own.clone();
        } else {
            self.nodes.push(node.clone());
            self.ever_made.push(node.clone());
        }
        let [start, end, other_start, other_end] = ends;
        for (one, other) in [(end, start), (other_end, other_start)] {
            one.remove_connection(other);
            other.remove_connection(one);
        }
        for own in [start, other_start, end, other_end] {
            if !node.position()?.equals_within(&*own.position()?, epsilon) {
                connect(&node, own);
            }
        }
        Ok(())
    }

    fn merge_near_nodes(&mut self, epsilon: f64) -> Result<()> {
        let mut left = self.nodes.len();
        let mut has_merged = true;
        while has_merged {
            has_merged = false;
            let mut index = 0;
            while index < self.nodes.len() {
                let is_connected = self.nodes[index].num_connected() > 0;
                let mut other = index + 1;
                while is_connected && other < self.nodes.len() {
                    if self.are_near(index, other, epsilon)? {
                        if left <= 3 {
                            return says(
                                "Eliminated so many duplicate points that resulting polygon has < 3 vertices!",
                            );
                        }
                        left -= 1;
                        has_merged = true;
                        self.merge(index, other)?;
                    }
                    other += 1;
                }
                index += 1;
            }
        }
        Ok(())
    }

    fn are_near(&self, index: usize, other: usize, epsilon: f64) -> Result<bool> {
        let [one, other] = [&self.nodes[index], &self.nodes[other]];
        let distance = &*one.position()? - &*other.position()?;
        Ok(other.num_connected() > 0 && distance.magnitude_squared() <= epsilon * epsilon)
    }

    fn merge(&mut self, index: usize, other: usize) -> Result<()> {
        let gone = self.nodes.remove(other);
        let kept = &self.nodes[index];
        for at in 0..gone.num_connected() {
            let connected = gone.item(at)?;
            if *connected != **kept {
                connect(kept, &connected);
            }
            connected.remove_connection(&gone);
        }
        gone.clear_connections();
        Ok(())
    }

    fn lowest(&self) -> Result<Option<NodeRef>> {
        let (mut low, mut right) = (f64::MAX, f64::MIN);
        let mut lowest = None;
        for node in &self.nodes {
            let point = node.position()?;
            let is_lower = point.y() < low;
            let is_beside = point.y().partial_cmp(&low) == Some(std::cmp::Ordering::Equal) && point.x() > right;
            if (is_lower || is_beside) && node.num_connected() > 1 {
                low = point.y();
                right = point.x();
                lowest = Some(node.clone());
            }
        }
        Ok(lowest)
    }

    fn outline(&self) -> Result<Option<Vec<PointRef>>> {
        let start = self.lowest()?.ok_or(Exception::ArgumentOutOfRange)?;
        let Some(mut next) = start.get_rightest_connection_from(&Point2D::new(1.0, 0.0))? else { return Ok(None) };
        let mut own = start.clone();
        let mut outline = vec![start.position()?];
        while *next != *start {
            if outline.len() > 4 * self.nodes.len() {
                return says(
                    "nodes should never be visited four times apiece (proof?), so we've probably hit a loop...crap",
                );
            }
            outline.push(next.position()?);
            let incoming = std::mem::replace(&mut own, next);
            match own.get_rightest_connection(&incoming)? {
                Some(rightest) => next = rightest,
                None => break,
            }
        }
        Ok(Some(outline))
    }
}

fn crossing_of(first: &[PointRef; 2], second: &[PointRef; 2], epsilon: f64) -> Option<Point2D> {
    let crossing = Point2D::origin();
    let rules = LineRules { first_is_segment: true, second_is_segment: true, coincident_end_point_collisions: true };
    let [first, second] = [first, second].map(|[start, end]| [&**start, &**end]);
    TriangulationUtil::lines_intersect2d_by(first, second, rules, Some(&crossing), epsilon).then_some(crossing)
}

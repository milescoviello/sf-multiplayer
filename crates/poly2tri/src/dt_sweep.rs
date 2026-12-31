use std::f64::consts::PI;
use std::rc::Rc;

use sf_runtime::math;

use super::advancing_front::{AdvancingFrontNode, NodeRef};
use super::exception::{Exception, PointOnEdgeException, Result, says};
use super::math_util::EPSILON;
use super::triangulatable::TriangulationMode;
use super::{
    DTSweepConstraint, DTSweepContext, DelaunayTriangle, Orientation, PointRef, TriangleRef, TriangulationUtil,
};

type Edge = Rc<DTSweepConstraint>;

/// Some points and edges send the original round in circles, and its stack is full after about as many calls.
const DEEPEST: usize = 10_000;

fn next_round(rounds: &mut usize) -> Result<()> {
    *rounds += 1;
    if *rounds > DEEPEST { Err(Exception::StackOverflow) } else { Ok(()) }
}

enum Step {
    Cross { ends: [PointRef; 2], triangle: Option<TriangleRef>, point: PointRef },
    Flip { ends: [PointRef; 2], t: TriangleRef, p: PointRef },
    Scan { ends: [PointRef; 2], flip_triangle: TriangleRef, t: TriangleRef, p: PointRef },
}

fn turn(one: &NodeRef, two: &NodeRef, three: &NodeRef) -> Orientation {
    TriangulationUtil::orient2d(&one.point, &two.point, &three.point)
}

fn there(triangle: Option<TriangleRef>) -> Result<TriangleRef> {
    triangle.ok_or(Exception::NullReference)
}

pub struct DTSweep;

impl DTSweep {
    pub fn triangulate(tcx: &mut DTSweepContext) -> Result<()> {
        tcx.create_advancing_front()?;
        Self::sweep(tcx)?;
        Self::fixup_constrained_edges(tcx)?;
        if tcx.triangulation_mode() == TriangulationMode::Polygon {
            Self::finalization_polygon(tcx)?;
        } else {
            Self::finalization_convex_hull(tcx)?;
            tcx.finalize_triangulation()?;
        }
        tcx.done();
        Ok(())
    }

    fn sweep(tcx: &mut DTSweepContext) -> Result<()> {
        for index in 1..tcx.points.len() {
            let point = tcx.points[index].clone();
            let Some(node) = Self::point_event(tcx, &point)? else { continue };
            for edge in point.as_triangulation_point()?.edges() {
                tcx.debug(|context| context.active_constraint = Some(edge.clone()));
                Self::edge_event(tcx, &edge, &node)?;
            }
        }
        Ok(())
    }

    fn fixup_constrained_edges(tcx: &DTSweepContext) -> Result<()> {
        for triangle in &tcx.triangles {
            for index in 0..3 {
                let point = triangle.point(index)?;
                if !triangle.get_constrained_edge_ccw(&point)? && triangle.get_edge_ccw(&point)?.is_some() {
                    triangle.mark_constrained_edge_at((index + 2) % 3)?;
                }
            }
        }
        Ok(())
    }

    fn flip_the_corner(tcx: &mut DTSweepContext, node: &NodeRef) -> Result<()> {
        let triangle = node.triangle()?;
        if !(triangle.contains(&node.next()?.point) && triangle.contains(&node.prev()?.point)) {
            return Ok(());
        }
        let across = there(triangle.neighbor_across_from(&node.point)?)?;
        let opposite = across.opposite_point(&triangle, &node.point)?;
        Self::rotate_triangle_pair(&triangle, &node.point, &across, &opposite)?;
        tcx.map_triangle_to_nodes(&triangle)?;
        tcx.map_triangle_to_nodes(&across)
    }

    fn finalization_convex_hull(tcx: &mut DTSweepContext) -> Result<()> {
        let first = tcx.front()?.head.next()?;
        Self::turn_advancing_front_convex(tcx, first.clone(), first.next()?)?;
        let last = tcx.front()?.tail.prev()?;
        Self::flip_the_corner(tcx, &last)?;
        let first = tcx.front()?.head.next()?;
        Self::flip_the_corner(tcx, &first)?;

        let head = tcx.front()?.head.clone();
        let last = tcx.front()?.tail.prev()?;
        let mut triangle = last.triangle()?;
        let mut point = last.point.clone();
        last.set_triangle(None);
        loop {
            tcx.remove_from_list(&triangle);
            point = triangle.point_ccw_from(&point)?;
            if Rc::ptr_eq(&point, &head.point) {
                break;
            }
            triangle = Self::cleared_for(&triangle, triangle.neighbor_ccw_from(&point)?)?;
        }
        let end = head.next()?.point.clone();
        point = triangle.point_cw_from(&head.point)?;
        let mut next = triangle.neighbor_cw_from(&head.point)?;
        triangle.clear()?;
        while !Rc::ptr_eq(&point, &end) {
            let triangle = there(next)?;
            tcx.remove_from_list(&triangle);
            point = triangle.point_ccw_from(&point)?;
            next = triangle.neighbor_ccw_from(&point)?;
            triangle.clear()?;
        }
        let front = tcx.front()?;
        front.head = head.next()?;
        front.head.set_prev(None);
        front.tail = front.tail.prev()?;
        front.tail.set_next(None);
        Ok(())
    }

    fn cleared_for(triangle: &TriangleRef, next: Option<TriangleRef>) -> Result<TriangleRef> {
        triangle.clear()?;
        there(next)
    }

    fn turn_advancing_front_convex(tcx: &mut DTSweepContext, mut b: NodeRef, mut c: NodeRef) -> Result<()> {
        let first = b.clone();
        while !Rc::ptr_eq(&c, &tcx.front()?.tail) {
            tcx.debug(|context| context.active_node = Some(c.clone()));
            if turn(&b, &c, &c.next()?) == Orientation::Ccw {
                Self::fill(tcx, &c)?;
                c = c.next()?;
            } else if !Rc::ptr_eq(&b, &first) && turn(&b.prev()?, &b, &c) == Orientation::Ccw {
                Self::fill(tcx, &b)?;
                b = b.prev()?;
            } else {
                let next = c.next()?;
                b = std::mem::replace(&mut c, next);
            }
        }
        Ok(())
    }

    fn clean_the_mesh_from(tcx: &mut DTSweepContext, node: &NodeRef) -> Result<()> {
        let mut triangle = node.triangle()?;
        while !triangle.get_constrained_edge_cw(&node.point)? {
            let Some(next) = triangle.neighbor_ccw_from(&node.point)? else { break };
            triangle = next;
        }
        tcx.mesh_clean(Some(triangle))
    }

    fn finalization_polygon(tcx: &mut DTSweepContext) -> Result<()> {
        let node = tcx.front()?.head.next()?;
        Self::clean_the_mesh_from(tcx, &node)
    }

    pub fn finalization_constraints(tcx: &mut DTSweepContext) -> Result<()> {
        let node = tcx.front()?.head.clone();
        Self::clean_the_mesh_from(tcx, &node)
    }

    fn point_event(tcx: &mut DTSweepContext, point: &PointRef) -> Result<Option<NodeRef>> {
        let found = tcx.locate_node(point)?;
        tcx.debug(|context| context.active_node.clone_from(&found));
        let Some(node) = found else { return Ok(None) };
        let new_node = Self::new_front_triangle(tcx, point, &node)?;
        if point.x() <= node.point.x() + EPSILON {
            Self::fill(tcx, &node)?;
        }
        Self::fill_advancing_front(tcx, &new_node)?;
        Ok(Some(new_node))
    }

    fn new_front_triangle(tcx: &mut DTSweepContext, point: &PointRef, node: &NodeRef) -> Result<NodeRef> {
        let next = node.next()?;
        let triangle = DelaunayTriangle::new(point.clone(), node.point.clone(), next.point.clone());
        triangle.mark_neighbor(&node.triangle()?)?;
        tcx.add(&triangle);
        let new_node = AdvancingFrontNode::new(point.clone());
        tcx.add_node(&new_node)?;
        new_node.set_next(Some(&next));
        new_node.set_prev(Some(node));
        next.set_prev(Some(&new_node));
        node.set_next(Some(&new_node));
        tcx.debug(|context| context.active_node = Some(new_node.clone()));
        if !Self::legalize(tcx, &triangle)? {
            tcx.map_triangle_to_nodes(&triangle)?;
        }
        Ok(new_node)
    }

    fn edge_event(tcx: &mut DTSweepContext, edge: &Edge, node: &NodeRef) -> Result<()> {
        tcx.edge_event.constrained_edge = Some(edge.clone());
        tcx.edge_event.right = edge.p().x() > edge.q().x();
        tcx.debug(|context| context.primary_triangle = node.triangle().ok());
        if !Self::is_edge_side_of_triangle(&node.triangle()?, &edge.p(), &edge.q())? {
            Self::fill_edge_event(tcx, edge, node)?;
            let first = Step::Cross { ends: [edge.p(), edge.q()], triangle: node.triangle().ok(), point: edge.q() };
            Self::go_through(tcx, first)?;
        }
        Ok(())
    }

    fn fill_edge_event(tcx: &mut DTSweepContext, edge: &Edge, node: &NodeRef) -> Result<()> {
        if tcx.edge_event.right {
            Self::fill_right_above_edge_event(tcx, edge, node)
        } else {
            Self::fill_left_above_edge_event(tcx, edge, node)
        }
    }

    fn is_seen_from(edge: &Edge, node: &NodeRef) -> Orientation {
        TriangulationUtil::orient2d(&edge.q(), &node.point, &edge.p())
    }

    fn fill_right_concave_edge_event(tcx: &mut DTSweepContext, edge: &Edge, node: &NodeRef) -> Result<()> {
        let mut rounds = 0;
        loop {
            Self::fill(tcx, &node.next()?)?;
            let next = node.next()?;
            if Rc::ptr_eq(&next.point, &edge.p())
                || Self::is_seen_from(edge, &next) != Orientation::Ccw
                || turn(node, &next, &next.next()?) != Orientation::Ccw
            {
                return Ok(());
            }
            next_round(&mut rounds)?;
        }
    }

    fn fill_right_convex_edge_event(tcx: &mut DTSweepContext, edge: &Edge, node: &NodeRef) -> Result<()> {
        let mut next = node.next()?;
        loop {
            let after = next.next()?;
            if turn(&next, &after, &after.next()?) == Orientation::Ccw {
                return Self::fill_right_concave_edge_event(tcx, edge, &next);
            }
            if Self::is_seen_from(edge, &after) != Orientation::Ccw {
                return Ok(());
            }
            next = after;
        }
    }

    fn fill_right_below_edge_event(tcx: &mut DTSweepContext, edge: &Edge, node: &NodeRef) -> Result<()> {
        let mut rounds = 0;
        tcx.debug(|context| context.active_node = Some(node.clone()));
        while node.point.x() < edge.p().x() {
            let next = node.next()?;
            if turn(node, &next, &next.next()?) == Orientation::Ccw {
                return Self::fill_right_concave_edge_event(tcx, edge, node);
            }
            Self::fill_right_convex_edge_event(tcx, edge, node)?;
            next_round(&mut rounds)?;
        }
        Ok(())
    }

    fn fill_right_above_edge_event(tcx: &mut DTSweepContext, edge: &Edge, node: &NodeRef) -> Result<()> {
        let mut node = node.clone();
        while node.next()?.point.x() < edge.p().x() {
            tcx.debug(|context| context.active_node = Some(node.clone()));
            if Self::is_seen_from(edge, &node.next()?) == Orientation::Ccw {
                Self::fill_right_below_edge_event(tcx, edge, &node)?;
            } else {
                node = node.next()?;
            }
        }
        Ok(())
    }

    fn fill_left_convex_edge_event(tcx: &mut DTSweepContext, edge: &Edge, node: &NodeRef) -> Result<()> {
        let mut prev = node.prev()?;
        loop {
            let before = prev.prev()?;
            if turn(&prev, &before, &before.prev()?) == Orientation::Cw {
                return Self::fill_left_concave_edge_event(tcx, edge, &prev);
            }
            if Self::is_seen_from(edge, &before) != Orientation::Cw {
                return Ok(());
            }
            prev = before;
        }
    }

    fn fill_left_concave_edge_event(tcx: &mut DTSweepContext, edge: &Edge, node: &NodeRef) -> Result<()> {
        let mut rounds = 0;
        loop {
            Self::fill(tcx, &node.prev()?)?;
            let prev = node.prev()?;
            if Rc::ptr_eq(&prev.point, &edge.p())
                || Self::is_seen_from(edge, &prev) != Orientation::Cw
                || turn(node, &prev, &prev.prev()?) != Orientation::Cw
            {
                return Ok(());
            }
            next_round(&mut rounds)?;
        }
    }

    fn fill_left_below_edge_event(tcx: &mut DTSweepContext, edge: &Edge, node: &NodeRef) -> Result<()> {
        let mut rounds = 0;
        tcx.debug(|context| context.active_node = Some(node.clone()));
        while node.point.x() > edge.p().x() {
            let prev = node.prev()?;
            if turn(node, &prev, &prev.prev()?) == Orientation::Cw {
                return Self::fill_left_concave_edge_event(tcx, edge, node);
            }
            Self::fill_left_convex_edge_event(tcx, edge, node)?;
            next_round(&mut rounds)?;
        }
        Ok(())
    }

    fn fill_left_above_edge_event(tcx: &mut DTSweepContext, edge: &Edge, node: &NodeRef) -> Result<()> {
        let mut node = node.clone();
        while node.prev()?.point.x() > edge.p().x() {
            tcx.debug(|context| context.active_node = Some(node.clone()));
            if Self::is_seen_from(edge, &node.prev()?) == Orientation::Cw {
                Self::fill_left_below_edge_event(tcx, edge, &node)?;
            } else {
                node = node.prev()?;
            }
        }
        Ok(())
    }

    fn is_edge_side_of_triangle(triangle: &TriangleRef, ep: &PointRef, eq: &PointRef) -> Result<bool> {
        let Some(index) = triangle.edge_index(ep, eq) else { return Ok(false) };
        triangle.mark_constrained_edge_at(index)?;
        if let Some(neighbor) = triangle.neighbor(index)? {
            neighbor.mark_constrained_edge(ep, eq)?;
        }
        Ok(true)
    }

    fn go_through(tcx: &mut DTSweepContext, first: Step) -> Result<()> {
        let mut steps = vec![(0, first)];
        while let Some((mut depth, step)) = steps.pop() {
            next_round(&mut depth)?;
            let next = match step {
                Step::Cross { ends, triangle, point } => Self::edge_event_from(tcx, ends, triangle, &point)?,
                Step::Flip { ends, t, p } => Self::flip_edge_event(tcx, ends, t, p)?,
                Step::Scan { ends, flip_triangle, t, p } => {
                    Self::flip_scan_edge_event(tcx, ends, flip_triangle, &t, &p)?
                }
            };
            steps.extend(next.into_iter().rev().map(|step| (depth, step)));
        }
        Ok(())
    }

    fn edge_event_from(
        tcx: &mut DTSweepContext,
        ends: [PointRef; 2],
        triangle: Option<TriangleRef>,
        point: &PointRef,
    ) -> Result<Vec<Step>> {
        tcx.debug(|context| context.primary_triangle.clone_from(&triangle));
        let triangle = there(triangle)?;
        let [ep, eq] = &ends;
        if Self::is_edge_side_of_triangle(&triangle, ep, eq)? {
            return Ok(vec![]);
        }
        let mut orientations = [Orientation::Collinear; 2];
        let beside = [DelaunayTriangle::point_ccw_from, DelaunayTriangle::point_cw_from];
        for (orientation, beside) in orientations.iter_mut().zip(beside) {
            let on_the_edge = beside(&triangle, point)?;
            *orientation = TriangulationUtil::orient2d(eq, &on_the_edge, ep);
            if *orientation == Orientation::Collinear {
                return Self::edge_event_over_a_point(tcx, ends, &triangle, point, on_the_edge);
            }
        }
        let next = match orientations {
            [Orientation::Cw, Orientation::Cw] => triangle.neighbor_ccw_from(point)?,
            [Orientation::Ccw, Orientation::Ccw] => triangle.neighbor_cw_from(point)?,
            _ => return Ok(vec![Step::Flip { ends, t: triangle, p: point.clone() }]),
        };
        Ok(vec![Step::Cross { ends, triangle: next, point: point.clone() }])
    }

    fn edge_event_over_a_point(
        tcx: &mut DTSweepContext,
        [ep, eq]: [PointRef; 2],
        triangle: &TriangleRef,
        point: &PointRef,
        on_the_edge: PointRef,
    ) -> Result<Vec<Step>> {
        if !(triangle.contains(&eq) && triangle.contains(&on_the_edge)) {
            let message = "EdgeEvent - Point on constrained edge not supported yet";
            return Err(Exception::PointOnEdge(PointOnEdgeException::new(message, ep, eq, on_the_edge)));
        }
        triangle.mark_constrained_edge(&eq, &on_the_edge)?;
        let edge = tcx.edge_event.constrained_edge.as_ref().ok_or(Exception::NullReference)?;
        edge.set_q(Some(&on_the_edge))?;
        let triangle = triangle.neighbor_across_from(point)?;
        Ok(vec![Step::Cross { ends: [ep, on_the_edge.clone()], triangle, point: on_the_edge }])
    }

    fn flip_edge_event(
        tcx: &mut DTSweepContext,
        ends: [PointRef; 2],
        t: TriangleRef,
        p: PointRef,
    ) -> Result<Vec<Step>> {
        let ot = there(t.neighbor_across_from(&p)?)?;
        let op = ot.opposite_point(&t, &p)?;
        tcx.debug(|context| {
            context.primary_triangle = Some(t.clone());
            context.secondary_triangle = Some(ot.clone());
        });
        let [ep, eq] = &ends;
        if !TriangulationUtil::in_scan_area(&p, &*t.point_ccw_from(&p)?, &*t.point_cw_from(&p)?, &op) {
            let Some(new_p) = Self::next_flip_point(ep, eq, &ot, &op)? else { return Ok(vec![]) };
            let scan = Step::Scan { ends: ends.clone(), flip_triangle: t.clone(), t: ot, p: new_p };
            return Ok(vec![scan, Step::Cross { ends, triangle: Some(t), point: p }]);
        }
        Self::rotate_triangle_pair(&t, &p, &ot, &op)?;
        tcx.map_triangle_to_nodes(&t)?;
        tcx.map_triangle_to_nodes(&ot)?;
        if !(Rc::ptr_eq(&p, eq) && Rc::ptr_eq(&op, ep)) {
            let orientation = TriangulationUtil::orient2d(eq, &op, ep);
            let t = Self::next_flip_triangle(tcx, orientation, [&t, &ot], &p, &op)?;
            return Ok(vec![Step::Flip { ends, t, p }]);
        }
        let edge = tcx.edge_event.constrained_edge.clone().ok_or(Exception::NullReference)?;
        if Rc::ptr_eq(eq, &edge.q()) && Rc::ptr_eq(ep, &edge.p()) {
            t.mark_constrained_edge(ep, eq)?;
            ot.mark_constrained_edge(ep, eq)?;
            Self::legalize(tcx, &t)?;
            Self::legalize(tcx, &ot)?;
        }
        Ok(vec![])
    }

    fn next_flip_point(ep: &PointRef, eq: &PointRef, ot: &TriangleRef, op: &PointRef) -> Result<Option<PointRef>> {
        match TriangulationUtil::orient2d(eq, op, ep) {
            Orientation::Cw => ot.point_ccw_from(op).map(Some),
            Orientation::Ccw => ot.point_cw_from(op).map(Some),
            Orientation::Collinear => Ok(None),
        }
    }

    fn next_flip_triangle(
        tcx: &mut DTSweepContext,
        o: Orientation,
        [t, ot]: [&TriangleRef; 2],
        p: &PointRef,
        op: &PointRef,
    ) -> Result<TriangleRef> {
        let (legal, next) = if o == Orientation::Ccw { (ot, t) } else { (t, ot) };
        let index = legal.edge_index(p, op).ok_or(Exception::IndexOutOfRange)?;
        legal.set_edge_is_delaunay(index, true)?;
        Self::legalize(tcx, legal)?;
        legal.clear_edge_is_delaunay();
        Ok(next.clone())
    }

    fn flip_scan_edge_event(
        tcx: &mut DTSweepContext,
        ends: [PointRef; 2],
        flip_triangle: TriangleRef,
        t: &TriangleRef,
        p: &PointRef,
    ) -> Result<Vec<Step>> {
        let Some(ot) = t.neighbor_across_from(p)? else {
            return says("[BUG:FIXME] FLIP failed due to missing triangle");
        };
        let op = ot.opposite_point(t, p)?;
        tcx.debug(|context| {
            context.primary_triangle = Some(t.clone());
            context.secondary_triangle = Some(ot.clone());
        });
        let [ep, eq] = &ends;
        let [ccw, cw] = [flip_triangle.point_ccw_from(eq)?, flip_triangle.point_cw_from(eq)?];
        if TriangulationUtil::in_scan_area(eq, &ccw, &cw, &op) {
            return Ok(vec![Step::Flip { ends: [eq.clone(), op.clone()], t: ot, p: op }]);
        }
        let next = Self::next_flip_point(ep, eq, &ot, &op)?;
        Ok(next.map(|p| Step::Scan { ends, flip_triangle, t: ot, p }).into_iter().collect())
    }

    fn fill_advancing_front(tcx: &mut DTSweepContext, n: &NodeRef) -> Result<()> {
        let is_wide = |angle: f64| angle > PI / 2.0 || angle < -PI / 2.0;
        let mut node = n.next()?;
        while node.has_next() && !is_wide(Self::hole_angle(&node)?) {
            Self::fill(tcx, &node)?;
            node = node.next()?;
        }
        node = n.prev()?;
        while node.has_prev() && !is_wide(Self::hole_angle(&node)?) {
            Self::fill(tcx, &node)?;
            node = node.prev()?;
        }
        if n.has_next() && n.next()?.has_next() && Self::basin_angle(n)? < PI * 3.0 / 4.0 {
            Self::fill_basin(tcx, n)?;
        }
        Ok(())
    }

    fn fill_basin(tcx: &mut DTSweepContext, node: &NodeRef) -> Result<()> {
        let next = node.next()?;
        let is_left = turn(node, &next, &next.next()?) == Orientation::Ccw;
        let left = if is_left { node.clone() } else { next };
        let mut bottom = left.clone();
        while bottom.has_next() && bottom.point.y() >= bottom.next()?.point.y() {
            bottom = bottom.next()?;
        }
        tcx.basin.left_node = Some(left.clone());
        tcx.basin.bottom_node = Some(bottom.clone());
        if Rc::ptr_eq(&bottom, &left) {
            return Ok(());
        }
        let mut right = bottom.clone();
        while right.has_next() && right.point.y() < right.next()?.point.y() {
            right = right.next()?;
        }
        tcx.basin.right_node = Some(right.clone());
        if Rc::ptr_eq(&right, &bottom) {
            return Ok(());
        }
        tcx.basin.width = right.point.x() - left.point.x();
        tcx.basin.left_highest = left.point.y() > right.point.y();
        Self::fill_basin_req(tcx, &left, bottom, &right)
    }

    fn fill_basin_req(tcx: &mut DTSweepContext, left: &NodeRef, mut node: NodeRef, right: &NodeRef) -> Result<()> {
        while !Self::is_shallow(tcx, left, &node, right) {
            Self::fill(tcx, &node)?;
            let (prev, next) = (node.prev()?, node.next()?);
            node = match (Rc::ptr_eq(&prev, left), Rc::ptr_eq(&next, right)) {
                (true, true) => return Ok(()),
                (true, false) => {
                    if turn(&node, &next, &next.next()?) == Orientation::Cw {
                        return Ok(());
                    }
                    next
                }
                (false, true) => {
                    if turn(&node, &prev, &prev.prev()?) == Orientation::Ccw {
                        return Ok(());
                    }
                    prev
                }
                (false, false) if prev.point.y() < next.point.y() => prev,
                (false, false) => next,
            };
        }
        Ok(())
    }

    fn is_shallow(tcx: &DTSweepContext, left: &NodeRef, node: &NodeRef, right: &NodeRef) -> bool {
        let highest = if tcx.basin.left_highest { left } else { right };
        tcx.basin.width > highest.point.y() - node.point.y()
    }

    fn hole_angle(node: &NodeRef) -> Result<f64> {
        let (next, prev) = (node.next()?, node.prev()?);
        let (x, y) = (node.point.x(), node.point.y());
        let (next_x, next_y) = (next.point.x() - x, next.point.y() - y);
        let (prev_x, prev_y) = (prev.point.x() - x, prev.point.y() - y);
        Ok(math::atan2(next_x * prev_y - next_y * prev_x, next_x * prev_x + next_y * prev_y))
    }

    fn basin_angle(node: &NodeRef) -> Result<f64> {
        let after = node.next()?.next()?;
        let x = node.point.x() - after.point.x();
        let y = node.point.y() - after.point.y();
        Ok(math::atan2(y, x))
    }

    fn fill(tcx: &mut DTSweepContext, node: &NodeRef) -> Result<()> {
        let (prev, next) = (node.prev()?, node.next()?);
        let [first, second, third] = [&prev, node, &next].map(|node| node.point.clone());
        let triangle = DelaunayTriangle::new(first, second, third);
        triangle.mark_neighbor(&prev.triangle()?)?;
        triangle.mark_neighbor(&node.triangle()?)?;
        tcx.add(&triangle);
        prev.set_next(Some(&next));
        next.set_prev(Some(&prev));
        tcx.remove_node(node)?;
        if !Self::legalize(tcx, &triangle)? {
            tcx.map_triangle_to_nodes(&triangle)?;
        }
        Ok(())
    }

    fn legalize(tcx: &mut DTSweepContext, t: &TriangleRef) -> Result<bool> {
        for index in 0..3 {
            if t.edge_is_delaunay().item(index)? {
                continue;
            }
            let Some(ot) = t.neighbor(index)? else { continue };
            let p = t.point(index)?;
            let op = ot.opposite_point(t, &p)?;
            let across = ot.index_of(&op)?;
            let is_constrained = ot.edge_is_constrained().item(across)?;
            if is_constrained || ot.edge_is_delaunay().item(across)? {
                t.set_constrained_edge_across(&p, is_constrained)?;
                continue;
            }
            if !TriangulationUtil::smart_incircle(&p, &*t.point_ccw_from(&p)?, &*t.point_cw_from(&p)?, &op) {
                continue;
            }
            t.set_edge_is_delaunay(index, true)?;
            ot.set_edge_is_delaunay(across, true)?;
            Self::rotate_triangle_pair(t, &p, &ot, &op)?;
            for triangle in [t, &ot] {
                if !Self::legalize(tcx, triangle)? {
                    tcx.map_triangle_to_nodes(triangle)?;
                }
            }
            t.set_edge_is_delaunay(index, false)?;
            ot.set_edge_is_delaunay(across, false)?;
            return Ok(true);
        }
        Ok(false)
    }

    fn rotate_triangle_pair(t: &TriangleRef, p: &PointRef, ot: &TriangleRef, op: &PointRef) -> Result<()> {
        let neighbors = [
            (ot, t.neighbor_ccw_from(p)?),
            (t, t.neighbor_cw_from(p)?),
            (t, ot.neighbor_ccw_from(op)?),
            (ot, ot.neighbor_cw_from(op)?),
        ];
        let constrained = [
            t.get_constrained_edge_ccw(p)?,
            t.get_constrained_edge_cw(p)?,
            ot.get_constrained_edge_ccw(op)?,
            ot.get_constrained_edge_cw(op)?,
        ];
        let delaunay = [
            t.get_delaunay_edge_ccw(p)?,
            t.get_delaunay_edge_cw(p)?,
            ot.get_delaunay_edge_ccw(op)?,
            ot.get_delaunay_edge_cw(op)?,
        ];
        t.legalize(p, op.clone())?;
        ot.legalize(op, p.clone())?;
        ot.set_delaunay_edge_ccw(p, delaunay[0])?;
        t.set_delaunay_edge_cw(p, delaunay[1])?;
        t.set_delaunay_edge_ccw(op, delaunay[2])?;
        ot.set_delaunay_edge_cw(op, delaunay[3])?;
        ot.set_constrained_edge_ccw(p, constrained[0])?;
        t.set_constrained_edge_cw(p, constrained[1])?;
        t.set_constrained_edge_ccw(op, constrained[2])?;
        ot.set_constrained_edge_cw(op, constrained[3])?;
        t.clear_neighbors();
        ot.clear_neighbors();
        for (triangle, neighbor) in neighbors {
            if let Some(neighbor) = neighbor {
                triangle.mark_neighbor(&neighbor)?;
            }
        }
        t.mark_neighbor(ot)
    }
}

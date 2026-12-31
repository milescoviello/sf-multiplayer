use std::rc::Rc;

use sf_runtime::sort;

use super::advancing_front::{AdvancingFront, AdvancingFrontNode, NodeRef};
use super::exception::{Exception, Result};
use super::triangulatable::{Triangulatable, TriangulationMode};
use super::{DTSweepConstraint, DTSweepPointComparator, DelaunayTriangle, PointRef, TriangleRef, TriangulationPoint};

const ALPHA: f32 = 0.3;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum TriangulationAlgorithm {
    #[default]
    DTSweep,
}

#[derive(Debug, Default)]
pub struct DTSweepBasin {
    pub left_node: Option<NodeRef>,
    pub bottom_node: Option<NodeRef>,
    pub right_node: Option<NodeRef>,
    pub width: f64,
    pub left_highest: bool,
}

#[derive(Debug, Default)]
pub struct DTSweepEdgeEvent {
    pub constrained_edge: Option<Rc<DTSweepConstraint>>,
    pub right: bool,
}

#[derive(Debug, Default)]
pub struct DTSweepDebugContext {
    pub primary_triangle: Option<TriangleRef>,
    pub secondary_triangle: Option<TriangleRef>,
    pub active_point: Option<PointRef>,
    pub active_node: Option<NodeRef>,
    pub active_constraint: Option<Rc<DTSweepConstraint>>,
}

impl DTSweepDebugContext {
    pub fn is_debug_context(&self) -> bool {
        true
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

#[derive(Default)]
pub struct DTSweepContext<'a> {
    pub triangles: Vec<TriangleRef>,
    pub points: Vec<PointRef>,
    pub front: Option<AdvancingFront>,
    pub basin: DTSweepBasin,
    pub edge_event: DTSweepEdgeEvent,
    pub head: Option<PointRef>,
    pub tail: Option<PointRef>,
    triangulatable: Option<&'a mut dyn Triangulatable>,
    triangulation_mode: Option<TriangulationMode>,
    step_count: usize,
    debug_context: Option<DTSweepDebugContext>,
    is_debug_enabled: bool,
    ever_made: Vec<TriangleRef>,
}

impl<'a> DTSweepContext<'a> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn algorithm(&self) -> TriangulationAlgorithm {
        TriangulationAlgorithm::DTSweep
    }

    pub fn triangulation_mode(&self) -> TriangulationMode {
        self.triangulation_mode.unwrap_or(TriangulationMode::Unconstrained)
    }

    pub fn triangulatable(&self) -> Option<&(dyn Triangulatable + 'a)> {
        self.triangulatable.as_deref()
    }

    pub fn step_count(&self) -> usize {
        self.step_count
    }

    pub fn is_debug_enabled(&self) -> bool {
        self.is_debug_enabled
    }

    pub fn set_is_debug_enabled(&mut self, value: bool) {
        if value {
            self.debug_context.get_or_insert_default();
        }
        self.is_debug_enabled = value;
    }

    pub fn debug_context(&self) -> Option<&DTSweepDebugContext> {
        self.debug_context.as_ref()
    }

    pub fn debug(&mut self, note: impl FnOnce(&mut DTSweepDebugContext)) {
        if let Some(context) = self.debug_context.as_mut().filter(|_| self.is_debug_enabled) {
            note(context);
        }
    }

    pub fn done(&mut self) {
        self.step_count += 1;
        if let Some(own) = &mut self.triangulatable {
            own.keep_alive(std::mem::take(&mut self.ever_made));
        }
    }

    pub(super) fn add(&mut self, triangle: &TriangleRef) {
        self.triangles.push(triangle.clone());
        self.ever_made.push(triangle.clone());
    }

    pub fn remove_from_list(&mut self, triangle: &TriangleRef) {
        if let Some(index) = self.triangles.iter().position(|own| Rc::ptr_eq(own, triangle)) {
            self.triangles.remove(index);
        }
    }

    pub fn mesh_clean(&mut self, triangle: Option<TriangleRef>) -> Result<()> {
        self.mesh_clean_req(triangle)
    }

    fn mesh_clean_req(&mut self, triangle: Option<TriangleRef>) -> Result<()> {
        let mut waiting = vec![triangle];
        while let Some(triangle) = waiting.pop() {
            let Some(triangle) = triangle.filter(|own| !own.is_interior()) else { continue };
            triangle.set_is_interior(true);
            self.triangulatable.as_mut().ok_or(Exception::NullReference)?.add_triangle(triangle.clone())?;
            for index in (0..3).rev() {
                if !triangle.edge_is_constrained().item(index)? {
                    waiting.push(triangle.neighbor(index)?);
                }
            }
        }
        Ok(())
    }

    pub fn clear(&mut self) {
        self.points.clear();
        if let Some(context) = &mut self.debug_context {
            context.clear();
        }
        self.step_count = 0;
        self.triangles.clear();
    }

    pub(super) fn front(&mut self) -> Result<&mut AdvancingFront> {
        self.front.as_mut().ok_or(Exception::NullReference)
    }

    pub fn add_node(&mut self, node: &NodeRef) -> Result<()> {
        self.front()?.add_node(node);
        Ok(())
    }

    pub fn remove_node(&mut self, node: &NodeRef) -> Result<()> {
        self.front()?.remove_node(node);
        Ok(())
    }

    pub fn locate_node(&mut self, point: &PointRef) -> Result<Option<NodeRef>> {
        self.front()?.locate_node(point.x())
    }

    pub fn create_advancing_front(&mut self) -> Result<()> {
        let first = self.points.first().ok_or(Exception::ArgumentOutOfRange)?.clone();
        let [tail, head] = [&self.tail, &self.head].map(|point| point.clone().ok_or(Exception::NullReference));
        let triangle = DelaunayTriangle::new(first, tail?, head?);
        self.add(&triangle);
        let node = |index: usize| triangle.point(index).map(AdvancingFrontNode::new);
        let (head, middle, tail) = (node(1)?, node(0)?, node(2)?);
        head.set_triangle(Some(&triangle));
        middle.set_triangle(Some(&triangle));
        head.set_next(Some(&middle));
        middle.set_next(Some(&tail));
        middle.set_prev(Some(&head));
        tail.set_prev(Some(&middle));
        let mut front = AdvancingFront::new(head, tail);
        front.add_node(&middle);
        self.front = Some(front);
        Ok(())
    }

    pub fn map_triangle_to_nodes(&mut self, t: &TriangleRef) -> Result<()> {
        for index in 0..3 {
            if t.neighbor(index)?.is_none()
                && let Some(node) = self.front()?.locate_point(&t.point_cw_from(&t.point(index)?)?)?
            {
                node.set_triangle(Some(t));
            }
        }
        Ok(())
    }

    pub fn prepare_triangulation(&mut self, t: &'a mut dyn Triangulatable) -> Result<()> {
        self.triangulation_mode = Some(t.triangulation_mode());
        t.prepare(self)?;
        self.triangulatable = Some(t);
        let first = self.points.first().ok_or(Exception::ArgumentOutOfRange)?;
        let (mut right, mut left, mut high, mut low) = (first.x(), first.x(), first.y(), first.y());
        for point in &self.points {
            right = if point.x() > right { point.x() } else { right };
            left = if point.x() < left { point.x() } else { left };
            high = if point.y() > high { point.y() } else { high };
            low = if point.y() < low { point.y() } else { low };
        }
        let beside = f64::from(ALPHA) * (right - left);
        let below = f64::from(ALPHA) * (high - low);
        self.head = Some(TriangulationPoint::at(right + beside, low - below));
        self.tail = Some(TriangulationPoint::at(left - beside, low - below));
        sort(&mut self.points, &|one: &PointRef, other: &PointRef| DTSweepPointComparator::compare(one, other));
        Ok(())
    }

    pub fn finalize_triangulation(&mut self) -> Result<()> {
        let triangles = std::mem::take(&mut self.triangles);
        self.triangulatable.as_mut().ok_or(Exception::NullReference)?.add_triangles(&triangles)
    }

    pub fn new_constraint(&mut self, a: &PointRef, b: &PointRef) -> Result<Rc<DTSweepConstraint>> {
        DTSweepConstraint::new_for_the_sweep(a, b)
    }
}

use std::collections::HashMap;
use std::ops::{Deref, DerefMut};
use std::rc::Rc;

use super::exception::{Exception, Result};
use super::point_list::PointList;
use super::triangulatable::{Settings, Triangulatable, TriangulationMode};
use super::{
    Contour, DTSweepContext, Point2D, Point2DList, PointRef, PointSet, PolygonError, PolygonUtil, Rect2D, TriangleRef,
    TriangulationConstraint, TriangulationPoint, WindingOrderType,
};

type ConstraintRef = Rc<TriangulationConstraint>;

#[derive(Debug, Default)]
pub struct Constraints {
    points: PointSet,
    map: HashMap<u32, usize>,
    in_order: Vec<ConstraintRef>,
}

impl Constraints {
    pub fn try_get_constraint(&self, constraint_code: u32) -> Option<ConstraintRef> {
        self.map.get(&constraint_code).map(|index| self.in_order[*index].clone())
    }

    fn the_same_point_of_the_set(&mut self, point: PointRef) -> Result<PointRef> {
        if let Some(own) = self.points.try_get_point(point.x(), point.y()) {
            return Ok(own);
        }
        self.points.put(point.clone(), None, true)?;
        Ok(point)
    }

    pub(super) fn add_constraint(&mut self, tc: ConstraintRef) -> Result<bool> {
        if self.map.contains_key(&tc.constraint_code()) {
            return Ok(true);
        }
        tc.set_p(Some(&self.the_same_point_of_the_set(tc.p())?))?;
        tc.set_q(Some(&self.the_same_point_of_the_set(tc.q())?))?;
        if self.map.insert(tc.constraint_code(), self.in_order.len()).is_some() {
            return Err(Exception::Argument);
        }
        self.in_order.push(tc);
        Ok(true)
    }

    pub(super) fn add_edge(&mut self, start: &PointRef, end: &PointRef) -> Result<ConstraintRef> {
        let constraint = Rc::new(TriangulationConstraint::new(start, end)?);
        self.add_constraint(constraint.clone())?;
        Ok(constraint)
    }
}

#[derive(Debug, Default)]
pub struct ConstrainedPointSet {
    constraints: Constraints,
    holes: Vec<Contour>,
}

impl Deref for ConstrainedPointSet {
    type Target = PointSet;
    fn deref(&self) -> &PointSet {
        &self.constraints.points
    }
}

impl DerefMut for ConstrainedPointSet {
    fn deref_mut(&mut self) -> &mut PointSet {
        &mut self.constraints.points
    }
}

impl PointList for ConstrainedPointSet {
    fn list(&self) -> &Point2DList {
        self.constraints.points.list()
    }

    fn list_mut(&mut self) -> &mut Point2DList {
        self.constraints.points.list_mut()
    }

    fn add(&mut self, p: PointRef) -> Result<()> {
        self.add_at(p, None, true)
    }

    fn add_at(&mut self, p: PointRef, index: Option<usize>, constrain_to_bounds: bool) -> Result<()> {
        self.constraints.points.add_at(p, index, constrain_to_bounds)
    }

    fn add_range_in_order(&mut self, points: &[PointRef], _: WindingOrderType) -> Result<()> {
        points.iter().try_for_each(|point| self.add(point.clone()))
    }

    fn remove(&mut self, p: &Point2D) -> bool {
        self.constraints.points.remove(p)
    }

    fn remove_at(&mut self, index: usize) {
        self.constraints.points.remove_at(index);
    }
}

impl ConstrainedPointSet {
    pub fn new(bounds: &[PointRef]) -> Result<Self> {
        let constraints = Constraints { points: PointSet::new(bounds)?, ..Constraints::default() };
        let mut own = Self { constraints, holes: Vec::new() };
        own.add_boundary_constraints()?;
        Ok(own)
    }

    pub fn with_constraints(bounds: &[PointRef], constraints: &[ConstraintRef]) -> Result<Self> {
        let mut own = Self::new(bounds)?;
        own.add_constraints(constraints)?;
        Ok(own)
    }

    pub fn with_indices(bounds: &[PointRef], indices: &[usize]) -> Result<Self> {
        let mut own = Self::new(bounds)?;
        let mut constraints = Vec::new();
        let point = |index: usize| {
            let index = *indices.get(index).ok_or(Exception::IndexOutOfRange)?;
            bounds.get(index).ok_or(Exception::ArgumentOutOfRange)
        };
        for index in (0..indices.len()).step_by(2) {
            constraints.push(Rc::new(TriangulationConstraint::new(point(index)?, point(index + 1)?)?));
        }
        own.add_constraints(&constraints)?;
        Ok(own)
    }

    fn corner(&mut self, x: f64, y: f64) -> Result<PointRef> {
        if let Some(point) = self.try_get_point(x, y) {
            return Ok(point);
        }
        let point = TriangulationPoint::at(x, y);
        self.add(point.clone())?;
        Ok(point)
    }

    fn add_boundary_constraints(&mut self) -> Result<()> {
        let (left, right, low, high) = (self.min_x(), self.max_x(), self.min_y(), self.max_y());
        let corners =
            [self.corner(left, low)?, self.corner(right, low)?, self.corner(right, high)?, self.corner(left, high)?];
        for (index, corner) in corners.iter().enumerate() {
            self.constraints.add_edge(corner, &corners[(index + 1) % 4])?;
        }
        Ok(())
    }

    pub fn add_points(&mut self, points: &[PointRef]) -> Result<bool> {
        let set = &mut self.constraints.points;
        points.iter().try_fold(true, |is_added, point| Ok(set.put(point.clone(), None, true)? && is_added))
    }

    pub fn add_hole(&mut self, points: &[PointRef], name: &str) -> Result<bool> {
        let parent = self.as_parent();
        let mut parts = vec![Contour::with_points(&parent, points, WindingOrderType::Unknown)?];
        if self.count() > 1 {
            for point in parts[0].points() {
                self.constrain_point_to_bounds(point);
            }
        }
        let mut index = 0;
        while index < parts.len() {
            parts[index].remove_duplicate_neighbor_points();
            parts[index].set_winding_order(WindingOrderType::Ccw);
            if self.is_repaired(&mut parts, index)? || parts[index].count() == 2 {
                index += 1;
            } else {
                parts.remove(index);
            }
        }
        let mut is_added = true;
        for (index, part) in parts.iter().enumerate() {
            match part.points() {
                [] | [_] => is_added = false,
                [start, end] => {
                    let code = TriangulationConstraint::constraint_code_of(Some(start), Some(end))?;
                    if self.try_get_constraint(code).is_none() {
                        self.constraints.add_edge(start, end)?;
                    }
                }
                points => {
                    let mut hole = Contour::with_points(&parent, points, WindingOrderType::Unknown)?;
                    hole.set_winding_order(WindingOrderType::Ccw);
                    hole.set_name(format!("{name}:{index}"));
                    self.holes.push(hole);
                }
            }
        }
        Ok(is_added)
    }

    fn is_repaired(&self, parts: &mut Vec<Contour>, index: usize) -> Result<bool> {
        let mut error = parts[index].check_polygon();
        while error != PolygonError::NONE {
            if error.has(PolygonError::NOT_ENOUGH_VERTICES) {
                return Ok(false);
            } else if error.has(PolygonError::NOT_SIMPLE) {
                let split = PolygonUtil::split_complex_polygon(parts[index].list(), parts[index].epsilon())?;
                parts.remove(index);
                for part in split {
                    let mut contour = Contour::new(self.as_parent());
                    contour.add_range(&part)?;
                    parts.push(contour);
                }
            } else if error.has(PolygonError::DEGENERATE) {
                parts[index].simplify_by(self.epsilon());
            } else {
                return Ok(false);
            }
            error = parts.get_mut(index).ok_or(Exception::ArgumentOutOfRange)?.check_polygon();
        }
        Ok(true)
    }

    pub fn add_constraints(&mut self, constraints: &[ConstraintRef]) -> Result<bool> {
        if constraints.is_empty() {
            return Ok(false);
        }
        let mut is_added = true;
        for constraint in constraints {
            if self.constrain_point_to_bounds(&constraint.p()) || self.constrain_point_to_bounds(&constraint.q()) {
                constraint.calculate_constraint_code()?;
            }
            if self.try_get_constraint(constraint.constraint_code()).is_none() {
                is_added = self.add_constraint(constraint.clone())? && is_added;
            }
        }
        Ok(is_added)
    }

    pub fn add_constraint(&mut self, tc: ConstraintRef) -> Result<bool> {
        self.constraints.add_constraint(tc)
    }

    pub fn try_get_constraint(&self, constraint_code: u32) -> Option<ConstraintRef> {
        self.constraints.try_get_constraint(constraint_code)
    }

    pub fn get_num_constraints(&self) -> usize {
        self.constraints.in_order.len()
    }

    pub fn get_constraint_enumerator(&self) -> std::slice::Iter<'_, ConstraintRef> {
        self.constraints.in_order.iter()
    }

    pub fn get_num_holes(&self) -> usize {
        self.holes.iter().map(|hole| hole.get_num_holes_below(false)).sum()
    }

    pub fn get_hole(&self, index: usize) -> Option<&Contour> {
        self.holes.get(index)
    }

    pub fn get_actual_holes(&self) -> Vec<&Contour> {
        let mut holes = Vec::new();
        for hole in &self.holes {
            hole.get_actual_holes(false, &mut holes);
        }
        holes
    }

    fn initialize_holes(&mut self) -> Result<()> {
        let parent = self.as_parent();
        Contour::initialize_holes(&mut self.holes, &parent, &mut self.constraints)?;
        self.holes.iter_mut().try_for_each(|hole| hole.initialize_own_holes(&mut self.constraints))
    }

    pub fn initialize(&mut self) -> Result<bool> {
        self.initialize_holes()?;
        Ok(self.constraints.points.initialize())
    }
}

impl Triangulatable for ConstrainedPointSet {
    fn triangles(&self) -> Result<Option<&[TriangleRef]>> {
        self.constraints.points.triangles()
    }

    fn triangulation_mode(&self) -> TriangulationMode {
        TriangulationMode::Constrained
    }

    fn settings(&self) -> &Rc<Settings> {
        self.constraints.points.settings()
    }

    fn bounds(&self) -> &Rect2D {
        self.constraints.points.bounds()
    }

    fn prepare(&mut self, tcx: &mut DTSweepContext) -> Result<()> {
        if self.initialize()? {
            self.constraints.points.prepare(tcx)?;
            for constraint in &self.constraints.in_order {
                tcx.new_constraint(&constraint.p(), &constraint.q())?;
            }
        }
        Ok(())
    }

    fn add_triangle(&mut self, t: TriangleRef) -> Result<()> {
        self.constraints.points.add_triangle(t)
    }

    fn add_triangles(&mut self, list: &[TriangleRef]) -> Result<()> {
        self.constraints.points.add_triangles(list)
    }

    fn clear_triangles(&mut self) -> Result<()> {
        self.constraints.points.clear_triangles()
    }

    fn keep_alive(&mut self, triangles: Vec<TriangleRef>) {
        self.constraints.points.keep_alive(triangles);
    }
}

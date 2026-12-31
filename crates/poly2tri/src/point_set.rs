use std::collections::HashMap;
use std::collections::hash_map::Entry;
use std::rc::Rc;

use super::exception::{Exception, Result};
use super::math_util::MathUtil;
use super::point_list::{PointList, is_a_point_list};
use super::triangulatable::{Settings, Triangulatable, TriangulationMode};
use super::{
    DTSweepContext, Point2D, Point2DList, PointRef, Rect2D, TriangleRef, TriangulationPoint, WindingOrderType,
};

#[derive(Debug, Default)]
pub struct PointSet {
    list: Point2DList,
    point_map: HashMap<u32, PointRef>,
    triangles: Option<Vec<TriangleRef>>,
    settings: Rc<Settings>,
    alive: Vec<TriangleRef>,
}

is_a_point_list!(PointSet);

impl PointList for PointSet {
    fn list(&self) -> &Point2DList {
        &self.list
    }

    fn list_mut(&mut self) -> &mut Point2DList {
        &mut self.list
    }

    fn add(&mut self, p: PointRef) -> Result<()> {
        self.add_at(p, None, false)
    }

    fn add_at(&mut self, p: PointRef, index: Option<usize>, constrain_to_bounds: bool) -> Result<()> {
        if p.as_triangulation_point().is_ok() {
            self.put(p, index, constrain_to_bounds)?;
        }
        Ok(())
    }

    fn add_range_in_order(&mut self, points: &[PointRef], _: WindingOrderType) -> Result<()> {
        points.iter().try_for_each(|point| self.add(point.clone()))
    }

    fn remove(&mut self, p: &Point2D) -> bool {
        let found = self.list.index_of(p);
        found.map(|index| self.list.points.remove(index)).is_some()
    }

    fn remove_at(&mut self, index: usize) {
        if index < self.count() {
            self.list.points.remove(index);
        }
    }
}

impl PointSet {
    pub fn new(bounds: &[PointRef]) -> Result<Self> {
        let mut own = Self::default();
        for bound in bounds {
            own.put(bound.clone(), None, false)?;
            own.list.bounding_box.add_point(bound);
        }
        own.list.epsilon = own.calculate_epsilon();
        own.list.winding_order = WindingOrderType::Unknown;
        Ok(own)
    }

    pub(super) fn put(&mut self, p: PointRef, index: Option<usize>, constrain_to_bounds: bool) -> Result<bool> {
        if constrain_to_bounds {
            self.constrain_point_to_bounds(&p);
        }
        let vertex_code = p.as_triangulation_point()?.vertex_code();
        if let Entry::Vacant(place) = self.point_map.entry(vertex_code) {
            place.insert(p.clone());
            self.list.put_in(p, index)?;
        }
        Ok(true)
    }

    pub fn add_points(&mut self, points: &[PointRef]) -> Result<bool> {
        points.iter().try_fold(true, |is_added, point| Ok(self.put(point.clone(), None, false)? && is_added))
    }

    pub fn try_get_point(&self, x: f64, y: f64) -> Option<PointRef> {
        self.point_map.get(&TriangulationPoint::create_vertex_code(x, y, self.precision())).cloned()
    }

    pub fn insert_point(&mut self, index: usize, item: PointRef) -> Result<()> {
        self.list.put_in(item, Some(index))
    }

    pub(super) fn constrain_point_to_bounds(&self, p: &Point2D) -> bool {
        let (x, y) = (p.x(), p.y());
        p.set_x(MathUtil::max(self.min_x(), p.x()));
        p.set_x(MathUtil::min(self.max_x(), p.x()));
        p.set_y(MathUtil::max(self.min_y(), p.y()));
        p.set_y(MathUtil::min(self.max_y(), p.y()));
        !p.equals(&Point2D::new(x, y))
    }

    pub fn initialize(&self) -> bool {
        true
    }
}

impl Triangulatable for PointSet {
    fn triangles(&self) -> Result<Option<&[TriangleRef]>> {
        Ok(self.triangles.as_deref())
    }

    fn triangulation_mode(&self) -> TriangulationMode {
        TriangulationMode::Unconstrained
    }

    fn settings(&self) -> &Rc<Settings> {
        &self.settings
    }

    fn bounds(&self) -> &Rect2D {
        self.bounding_box()
    }

    fn prepare(&mut self, tcx: &mut DTSweepContext) -> Result<()> {
        self.triangles = Some(Vec::with_capacity(self.count()));
        tcx.points.extend_from_slice(self.points());
        Ok(())
    }

    fn add_triangle(&mut self, t: TriangleRef) -> Result<()> {
        self.triangles.as_mut().ok_or(Exception::NullReference)?.push(t);
        Ok(())
    }

    fn add_triangles(&mut self, list: &[TriangleRef]) -> Result<()> {
        list.iter().try_for_each(|triangle| self.add_triangle(triangle.clone()))
    }

    fn clear_triangles(&mut self) -> Result<()> {
        self.triangles.as_mut().ok_or(Exception::NullReference)?.clear();
        Ok(())
    }

    fn keep_alive(&mut self, triangles: Vec<TriangleRef>) {
        self.alive = triangles;
    }
}

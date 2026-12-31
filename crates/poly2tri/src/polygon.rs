use std::collections::HashMap;
use std::rc::Rc;

use super::exception::{Exception, Result};
use super::point_list::{PointList, is_a_point_list};
use super::triangulatable::{Settings, Triangulatable, TriangulationMode};
use super::{DTSweepContext, Point2D, Point2DList, PointRef, PolygonUtil, Rect2D, TriangleRef, WindingOrderType};

#[derive(Debug, Default)]
pub struct Polygon {
    list: Point2DList,
    point_map: HashMap<u32, PointRef>,
    triangles: Option<Vec<TriangleRef>>,
    holes: Option<Vec<Self>>,
    steiner_points: Option<Vec<PointRef>>,
    last: Option<PointRef>,
    settings: Rc<Settings>,
    alive: Vec<TriangleRef>,
}

is_a_point_list!(Polygon);

impl PointList for Polygon {
    fn list(&self) -> &Point2DList {
        &self.list
    }

    fn list_mut(&mut self) -> &mut Point2DList {
        &mut self.list
    }

    fn add_at(&mut self, p: PointRef, index: Option<usize>, calculate: bool) -> Result<()> {
        let Ok(vertex_code) = p.as_triangulation_point().map(super::TriangulationPoint::vertex_code) else {
            return Ok(());
        };
        if self.point_map.contains_key(&vertex_code) {
            return Ok(());
        }
        self.point_map.insert(vertex_code, p.clone());
        self.list.put(&p, index, calculate)?;
        let Ok(point) = p.as_polygon_point() else { return Ok(()) };
        point.set_previous(self.last.as_ref());
        if let Some(last) = &self.last {
            let last = last.as_polygon_point()?;
            point.set_next(last.next().as_ref());
            last.set_next(Some(&p));
        }
        self.last = Some(p);
        Ok(())
    }
}

impl Polygon {
    pub fn new(points: &[PointRef]) -> Result<Self> {
        if points.len() < 3 {
            return Err(Exception::Argument);
        }
        let mut own = Self::default();
        own.add_points(points, WindingOrderType::Unknown)?;
        Ok(own)
    }

    pub fn holes(&self) -> Option<&[Self]> {
        self.holes.as_deref()
    }

    pub fn add_points(&mut self, points: &[PointRef], winding_order: WindingOrderType) -> Result<()> {
        if points.is_empty() {
            return Ok(());
        }
        let is_turned = self.list.is_turned_by(winding_order);
        for index in 0..points.len() {
            let index = if is_turned { points.len() - index - 1 } else { index };
            self.add_at(points[index].clone(), None, false)?;
        }
        self.list.finish_the_range();
        Ok(())
    }

    pub fn remove_point(&mut self, p: &Point2D) -> Result<()> {
        let point = p.as_polygon_point()?;
        let (next, previous) = (point.next(), point.previous());
        previous.as_ref().ok_or(Exception::NullReference)?.as_polygon_point()?.set_next(next.as_ref());
        next.as_ref().ok_or(Exception::NullReference)?.as_polygon_point()?.set_previous(previous.as_ref());
        if let Some(index) = self.list.index_of(p) {
            self.list.points.remove(index);
        }
        self.list.bounding_box.clear();
        for point in &self.list.points {
            point.as_polygon_point().map_err(|_| Exception::InvalidCast)?;
            self.list.bounding_box.add_point(point);
        }
        Ok(())
    }

    pub fn add_steiner_point(&mut self, point: PointRef) {
        self.steiner_points.get_or_insert_default().push(point);
    }

    pub fn add_steiner_points(&mut self, points: &[PointRef]) {
        self.steiner_points.get_or_insert_default().extend_from_slice(points);
    }

    pub fn clear_steiner_points(&mut self) {
        if let Some(points) = &mut self.steiner_points {
            points.clear();
        }
    }

    pub fn add_hole(&mut self, poly: Self) {
        self.holes.get_or_insert_default().push(poly);
    }

    pub fn is_point_inside(&self, p: &Point2D) -> bool {
        PolygonUtil::point_in_polygon2d(self.points(), p)
    }

    fn constrain_the_edges(&self, tcx: &mut DTSweepContext) -> Result<()> {
        let points = self.points();
        for edge in points.windows(2) {
            tcx.new_constraint(&edge[0], &edge[1])?;
        }
        let [first, last] = [points.first(), points.last()].map(|point| point.ok_or(Exception::ArgumentOutOfRange));
        tcx.new_constraint(first?, last?)?;
        tcx.points.extend_from_slice(points);
        Ok(())
    }
}

impl Triangulatable for Polygon {
    fn triangles(&self) -> Result<Option<&[TriangleRef]>> {
        Ok(self.triangles.as_deref())
    }

    fn triangulation_mode(&self) -> TriangulationMode {
        TriangulationMode::Polygon
    }

    fn settings(&self) -> &Rc<Settings> {
        &self.settings
    }

    fn bounds(&self) -> &Rect2D {
        self.bounding_box()
    }

    fn prepare(&mut self, tcx: &mut DTSweepContext) -> Result<()> {
        self.triangles = Some(Vec::with_capacity(self.count()));
        self.constrain_the_edges(tcx)?;
        self.holes.iter().flatten().try_for_each(|hole| hole.constrain_the_edges(tcx))?;
        tcx.points.extend(self.steiner_points.iter().flatten().cloned());
        Ok(())
    }

    fn add_triangle(&mut self, t: TriangleRef) -> Result<()> {
        self.triangles.as_mut().ok_or(Exception::NullReference)?.push(t);
        Ok(())
    }

    fn add_triangles(&mut self, list: &[TriangleRef]) -> Result<()> {
        self.triangles.as_mut().ok_or(Exception::NullReference)?.extend_from_slice(list);
        Ok(())
    }

    fn clear_triangles(&mut self) -> Result<()> {
        if let Some(triangles) = &mut self.triangles {
            triangles.clear();
        }
        Ok(())
    }

    fn keep_alive(&mut self, triangles: Vec<TriangleRef>) {
        self.alive = triangles;
    }
}

#[derive(Debug, Default)]
pub struct PolygonSet {
    polygons: Vec<Polygon>,
}

impl PolygonSet {
    pub fn new(poly: Polygon) -> Self {
        Self { polygons: vec![poly] }
    }

    pub fn polygons(&self) -> &[Polygon] {
        &self.polygons
    }

    pub fn polygons_mut(&mut self) -> &mut [Polygon] {
        &mut self.polygons
    }

    pub fn add(&mut self, p: Polygon) {
        self.polygons.push(p);
    }
}

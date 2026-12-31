use std::fmt;
use std::rc::Rc;

use sf_runtime::Random;

use super::constrained_point_set::Constraints;
use super::exception::{Exception, Result, says};
use super::point_list::{PointList, is_a_point_list};
use super::polygon_util::{PolyOperation, PolyUnionError};
use super::triangulatable::{Parent, Settings, Triangulatable, TriangulationMode};
use super::{
    DTSweepContext, Point2D, Point2DList, PointRef, PolygonOperationContext, PolygonUtil, Rect2D, TriangleRef,
    TriangulationConstraint, TriangulationPoint, WindingOrderType,
};

#[derive(Debug)]
pub struct Contour {
    list: Point2DList,
    holes: Vec<Self>,
    parent: Parent,
    name: String,
}

is_a_point_list!(Contour);

fn for_a_triangulation(p: PointRef) -> PointRef {
    if p.as_triangulation_point().is_ok() { p } else { TriangulationPoint::at(p.x(), p.y()) }
}

impl PointList for Contour {
    fn list(&self) -> &Point2DList {
        &self.list
    }

    fn list_mut(&mut self) -> &mut Point2DList {
        &mut self.list
    }

    fn add_at(&mut self, p: PointRef, index: Option<usize>, calculate: bool) -> Result<()> {
        self.list.put(&for_a_triangulation(p), index, calculate)
    }

    fn add_range_in_order(&mut self, points: &[PointRef], winding_order: WindingOrderType) -> Result<()> {
        self.list.put_range(points.iter().cloned().map(for_a_triangulation), winding_order);
        Ok(())
    }
}

impl Contour {
    pub fn new(parent: Parent) -> Self {
        Self { list: Point2DList::default(), holes: Vec::new(), parent, name: String::new() }
    }

    pub fn with_points(parent: &Parent, points: &[PointRef], winding_order: WindingOrderType) -> Result<Self> {
        let mut own = Self::new(parent.clone());
        own.add_points(points, winding_order)?;
        Ok(own)
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn set_name(&mut self, value: String) {
        self.name = value;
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

    fn belong_to(&mut self, parent: &Parent) {
        self.parent = parent.clone();
        self.holes.iter_mut().for_each(|hole| hole.belong_to(parent));
    }

    pub(super) fn add_hole(&mut self, mut c: Self) {
        c.belong_to(&self.parent);
        self.holes.push(c);
    }

    pub fn get_num_holes_below(&self, parent_is_hole: bool) -> usize {
        let below: usize = self.holes.iter().map(|hole| hole.get_num_holes_below(!parent_is_hole)).sum();
        usize::from(!parent_is_hole) + below
    }

    pub fn get_num_holes(&self) -> usize {
        self.holes.len()
    }

    pub fn get_hole(&self, index: usize) -> Option<&Self> {
        self.holes.get(index)
    }

    pub fn get_actual_holes<'a>(&'a self, parent_is_hole: bool, holes: &mut Vec<&'a Self>) {
        if parent_is_hole {
            holes.push(self);
        }
        for hole in &self.holes {
            hole.get_actual_holes(!parent_is_hole, holes);
        }
    }

    pub fn get_hole_enumerator(&self) -> std::slice::Iter<'_, Self> {
        self.holes.iter()
    }

    pub(super) fn initialize_own_holes(&mut self, cps: &mut Constraints) -> Result<()> {
        Self::initialize_holes(&mut self.holes, &self.parent, cps)?;
        self.holes.iter_mut().try_for_each(|hole| hole.initialize_own_holes(cps))
    }

    pub(super) fn initialize_holes(holes: &mut Vec<Self>, parent: &Parent, cps: &mut Constraints) -> Result<()> {
        forget_the_same(holes);
        let mut index = 0;
        while index < holes.len() {
            if stays_beside_the_others(holes, index, parent)? {
                index += 1;
            }
        }
        holes.iter_mut().try_for_each(|hole| hole.constrain_the_edges(cps))
    }

    fn with_bounds(&self) -> (&[PointRef], &Rect2D) {
        (self.points(), self.bounding_box())
    }

    fn united_with(mut self, mut other: Self, ctx: &mut PolygonOperationContext, parent: &Parent) -> Result<Self> {
        let mut union = Self::new(parent.clone());
        union.add_range(ctx.union())?;
        union.name = format!("({} UNION {})", self.name, other.name);
        union.set_winding_order(WindingOrderType::Ccw);
        for hole in self.holes.drain(..).chain(other.holes.drain(..)) {
            union.add_hole(hole);
        }
        let mut intersection = Self::new(union.as_parent());
        intersection.add_range(ctx.intersect())?;
        intersection.name = format!("({} INTERSECT {})", self.name, other.name);
        intersection.set_winding_order(WindingOrderType::Ccw);
        union.add_hole(intersection);
        Ok(union)
    }

    fn constrain_the_edges(&mut self, cps: &mut Constraints) -> Result<()> {
        for index in 0..self.count() {
            let ends = [index, self.next_index(index)];
            let [start, end] = [self.item(ends[0])?, self.item(ends[1])?];
            let code = TriangulationConstraint::constraint_code_of(Some(&start), Some(&end))?;
            let constraint = match cps.try_get_constraint(code) {
                Some(constraint) => constraint,
                None => cps.add_edge(&start, &end)?,
            };
            for point in [constraint.p(), constraint.q()] {
                let code = point.as_triangulation_point()?.vertex_code();
                for end in ends {
                    if self.item(end)?.as_triangulation_point()?.vertex_code() == code {
                        self.set_item(end, point)?;
                        break;
                    }
                }
            }
        }
        Ok(())
    }

    pub fn find_point_in_contour(&self, random: &mut Random) -> Option<Point2D> {
        if self.count() < 3 {
            return None;
        }
        let point = self.get_centroid();
        while !self.is_point_inside_contour(&point) {
            point.set_x(random.next_double() * (self.max_x() - self.min_x()) + self.min_x());
            point.set_y(random.next_double() * (self.max_y() - self.min_y()) + self.min_y());
        }
        Some(point)
    }

    pub fn is_point_inside_contour(&self, p: &Point2D) -> bool {
        PolygonUtil::point_in_polygon2d(self.points(), p)
            && !self.holes.iter().any(|hole| hole.is_point_inside_contour(p))
    }
}

fn forget_the_same(holes: &mut Vec<Contour>) {
    let mut index = 0;
    while index < holes.len() {
        let mut other = index + 1;
        while other < holes.len() {
            if PolygonUtil::polygons_are_same2d(holes[index].points(), holes[other].points()) {
                holes.remove(other);
            } else {
                other += 1;
            }
        }
        index += 1;
    }
}

fn stays_beside_the_others(holes: &mut Vec<Contour>, index: usize, parent: &Parent) -> Result<bool> {
    let mut other = index + 1;
    while other < holes.len() {
        let [one, two] = [&holes[index], &holes[other]];
        if PolygonUtil::polygon_contains_polygon_by(one.with_bounds(), two.with_bounds(), false) {
            let inner = holes.remove(other);
            holes[index].add_hole(inner);
            continue;
        }
        if PolygonUtil::polygon_contains_polygon_by(two.with_bounds(), one.with_bounds(), false) {
            let inner = holes.remove(index);
            holes[other - 1].add_hole(inner);
            return Ok(false);
        }
        if !PolygonUtil::polygons_intersect2d(one.with_bounds(), two.with_bounds()) {
            other += 1;
            continue;
        }
        let mut ctx = PolygonOperationContext::default();
        if !ctx.init(PolyOperation::UNION | PolyOperation::INTERSECT, one.list(), two.list())? {
            if ctx.error == PolyUnionError::Poly1InsidePoly2 {
                let inner = holes.remove(index);
                holes[other - 1].add_hole(inner);
                return Ok(false);
            }
            return says("PolygonOperationContext.Init had an error during initialization");
        }
        if PolygonUtil::polygon_operation(&mut ctx)? != PolyUnionError::None {
            return says("PolygonOperation had an error!");
        }
        let two = holes.remove(other);
        let one = holes.remove(index);
        holes.insert(index, one.united_with(two, &mut ctx, parent)?);
        other = index + 1;
    }
    Ok(true)
}

impl fmt::Display for Contour {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "{} : {}", self.name, self.list)
    }
}

fn never<T>(text: &'static str) -> Result<T> {
    Err(Exception::NotImplemented(text))
}

impl Triangulatable for Contour {
    fn triangles(&self) -> Result<Option<&[TriangleRef]>> {
        never("PolyHole.Triangles should never get called")
    }

    fn triangulation_mode(&self) -> TriangulationMode {
        self.parent.mode
    }

    fn settings(&self) -> &Rc<Settings> {
        &self.parent.settings
    }

    fn set_file_name(&mut self, _: Option<&str>) {}

    fn set_display_flip_x(&mut self, _: bool) {}

    fn set_display_flip_y(&mut self, _: bool) {}

    fn set_display_rotate(&mut self, _: f32) {}

    fn set_precision(&mut self, _: f64) {}

    fn bounds(&self) -> &Rect2D {
        self.bounding_box()
    }

    fn prepare(&mut self, _: &mut DTSweepContext) -> Result<()> {
        never("PolyHole.Prepare should never get called")
    }

    fn add_triangle(&mut self, _: TriangleRef) -> Result<()> {
        never("PolyHole.AddTriangle should never get called")
    }

    fn add_triangles(&mut self, _: &[TriangleRef]) -> Result<()> {
        never("PolyHole.AddTriangles should never get called")
    }

    fn clear_triangles(&mut self) -> Result<()> {
        never("PolyHole.ClearTriangles should never get called")
    }

    fn keep_alive(&mut self, _: Vec<TriangleRef>) {}
}

use std::collections::HashMap;
use std::f64::consts::PI;
use std::rc::Rc;

use sf_runtime::math;

use super::edge::{Edge, EdgeIntersectInfo};
use super::exception::{Exception, Result};
use super::math_util::MathUtil;
use super::point_list::PointList;
use super::polygon_util::{PolyOperation, PolyUnionError};
use super::{Point2D, Point2DList, PointRef, TriangulationUtil, WindingOrderType};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    First,
    Second,
}

impl Side {
    #[must_use]
    pub fn other(self) -> Self {
        if self == Self::First { Self::Second } else { Self::First }
    }
}

#[derive(Debug)]
pub struct PolygonOperationContext {
    pub operations: PolyOperation,
    pub original_polygon1: Option<Point2DList>,
    pub original_polygon2: Option<Point2DList>,
    pub polygons: Option<[Point2DList; 2]>,
    pub intersections: Option<Vec<EdgeIntersectInfo>>,
    pub starting_index: Option<usize>,
    pub error: PolyUnionError,
    pub vector_angles: [Vec<Option<bool>>; 2],
    pub output: HashMap<u32, Point2DList>,
}

impl Default for PolygonOperationContext {
    fn default() -> Self {
        Self {
            operations: PolyOperation::NONE,
            original_polygon1: None,
            original_polygon2: None,
            polygons: None,
            intersections: None,
            starting_index: Some(0),
            error: PolyUnionError::None,
            vector_angles: [Vec::new(), Vec::new()],
            output: HashMap::new(),
        }
    }
}

impl PolygonOperationContext {
    pub fn union(&mut self) -> &mut Point2DList {
        self.output.entry(PolyOperation::UNION.0).or_default()
    }

    pub fn intersect(&mut self) -> &mut Point2DList {
        self.output.entry(PolyOperation::INTERSECT.0).or_default()
    }

    pub fn subtract(&mut self) -> &mut Point2DList {
        self.output.entry(PolyOperation::SUBTRACT.0).or_default()
    }

    pub fn clear(&mut self) {
        *self = Self { starting_index: None, ..Self::default() };
    }

    pub fn init(&mut self, operations: PolyOperation, polygon1: &Point2DList, polygon2: &Point2DList) -> Result<bool> {
        self.clear();
        self.operations = operations;
        self.original_polygon1 = Some(polygon1.clone());
        self.original_polygon2 = Some(polygon2.clone());
        let mut both = [polygon1.clone(), polygon2.clone()];
        for polygon in &mut both {
            polygon.set_winding_order(WindingOrderType::Ccw);
        }
        let mut intersections = Self::vertices_intersect(&both)?;
        if intersections.is_empty() {
            self.polygons = Some(both);
            self.intersections = Some(intersections);
            self.error = PolyUnionError::NoIntersections;
            return Ok(false);
        }
        Self::start_at_the_intersection_before(&mut intersections)?;
        for own in &intersections {
            for (polygon, edge) in both.iter_mut().zip([&own.edge_one, &own.edge_two]) {
                if !polygon.contains(&own.intersection_point) {
                    let start = edge.edge_start.as_ref().ok_or(Exception::NullReference)?;
                    let after_the_start = polygon.index_of(start).map_or(0, |index| index + 1);
                    polygon.insert(after_the_start, own.intersection_point.clone())?;
                }
            }
        }
        self.vector_angles = [vec![None; both[1].count()], vec![None; both[0].count()]];
        for index in 0..both[0].count() {
            let is_inside = self.point_in_polygon_angle(&*both[0].item(index)?, &both[1]);
            self.vector_angles[1][index] = Some(is_inside);
            if is_inside {
                self.starting_index = Some(index);
                break;
            }
        }
        self.polygons = Some(both);
        self.intersections = Some(intersections);
        if self.starting_index.is_none() {
            self.error = PolyUnionError::Poly1InsidePoly2;
        }
        Ok(self.starting_index.is_some())
    }

    fn start_at_the_intersection_before(intersections: &mut [EdgeIntersectInfo]) -> Result<()> {
        let is_the_same = |one: &Edge, other: &Edge| -> Result<bool> {
            let same = |one: &Option<PointRef>, other: &Option<PointRef>| {
                Ok(one.as_ref().ok_or(Exception::NullReference)?.equals(other.as_ref().ok_or(Exception::ArgumentNull)?))
            };
            Ok(same(&one.edge_start, &other.edge_start)? && same(&one.edge_end, &other.edge_end)?)
        };
        for index in 0..intersections.len() {
            let (before, after) = intersections.split_at_mut(index + 1);
            let own = &before[index];
            for other in after {
                if is_the_same(&own.edge_one, &other.edge_one)? {
                    other.edge_one.edge_start = Some(own.intersection_point.clone());
                }
                if is_the_same(&own.edge_two, &other.edge_two)? {
                    other.edge_two.edge_start = Some(own.intersection_point.clone());
                }
            }
        }
        Ok(())
    }

    fn vertices_intersect([polygon1, polygon2]: &[Point2DList; 2]) -> Result<Vec<EdgeIntersectInfo>> {
        let mut intersections = Vec::new();
        let epsilon = MathUtil::min(polygon1.epsilon(), polygon2.epsilon());
        for index in 0..polygon1.count() {
            let one = [polygon1.item(index)?, polygon1.item(polygon1.next_index(index))?];
            for index in 0..polygon2.count() {
                let other = [polygon2.item(index)?, polygon2.item(polygon2.next_index(index))?];
                let point = Point2D::origin();
                let [first, second] = [&one, &other].map(|[start, end]| [&**start, &**end]);
                if TriangulationUtil::lines_intersect2d(first, second, Some(&point), epsilon) {
                    let [one, other] = [&one, &other].map(|[start, end]| Edge::new(start.clone(), end.clone()));
                    intersections.push(EdgeIntersectInfo::new(one, other, Rc::new(point)));
                }
            }
        }
        Ok(intersections)
    }

    pub fn point_in_polygon_angle(&self, point: &Point2D, polygon: &Point2DList) -> bool {
        let mut angle = 0.0;
        for (index, own) in polygon.points().iter().enumerate() {
            let next = &polygon.points()[polygon.next_index(index)];
            angle += self.vector_angle(&(&**own - point), &(&**next - point));
        }
        angle.abs() >= PI || angle.is_nan()
    }

    #[allow(clippy::unused_self, reason = "a method of an object in the original as well")]
    pub fn vector_angle(&self, p1: &Point2D, p2: &Point2D) -> f64 {
        let mut angle = math::atan2(p2.y(), p2.x()) - math::atan2(p1.y(), p1.x());
        while angle > PI {
            angle -= PI * 2.0;
        }
        while angle < -PI {
            angle += PI * 2.0;
        }
        angle
    }

    pub(super) fn polygon(&self, side: Side) -> Result<&Point2DList> {
        self.polygons.as_ref().map(|polygons| &polygons[side as usize]).ok_or(Exception::NullReference)
    }

    pub(super) fn intersections(&self) -> Result<&[EdgeIntersectInfo]> {
        self.intersections.as_deref().ok_or(Exception::NullReference)
    }

    pub(super) fn start(&self) -> Result<PointRef> {
        self.polygon(Side::First)?.item(self.starting_index.ok_or(Exception::ArgumentOutOfRange)?)
    }

    pub(super) fn most(&self) -> Result<usize> {
        Ok(self.polygon(Side::First)?.count() + self.polygon(Side::Second)?.count())
    }

    fn is_inside(&mut self, side: Side, index_on_the_other: usize) -> Result<bool> {
        let known = self.vector_angles[side as usize].get(index_on_the_other);
        if let Some(is_inside) = known.ok_or(Exception::ArgumentOutOfRange)? {
            return Ok(*is_inside);
        }
        let point = self.polygon(side.other())?.item(index_on_the_other)?;
        let is_inside = self.point_in_polygon_angle(&point, self.polygon(side)?);
        self.vector_angles[side as usize][index_on_the_other] = Some(is_inside);
        Ok(is_inside)
    }

    pub(super) fn other_way(
        &mut self,
        on: &mut Side,
        index: usize,
        beside: fn(&Point2DList, usize) -> usize,
        turns_when_inside: bool,
    ) -> Result<Option<usize>> {
        let own = self.polygon(*on)?;
        let (point, epsilon) = (own.item(index)?, own.epsilon());
        for crossing in 0..self.intersections()?.len() {
            let crossing = self.intersections()?[crossing].intersection_point.clone();
            if !point.equals_within(&crossing, epsilon) {
                continue;
            }
            let other = self.polygon(on.other())?;
            let found = other.index_of(&crossing).ok_or(Exception::ArgumentOutOfRange)?;
            if self.is_inside(*on, beside(other, found))? == turns_when_inside {
                *on = on.other();
                return Ok(Some(found));
            }
        }
        Ok(None)
    }
}

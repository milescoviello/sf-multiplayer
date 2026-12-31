use std::cell::RefCell;
use std::rc::{Rc, Weak};

use super::triangulation_point::VERTEX_CODE_DEFAULT_PRECISION;
use super::{Exception, PointRef, Result, TriangulationPoint};

/// The list of the polygon owns its points, so these only point at their neighbours.
#[derive(Debug, Default)]
pub struct PolygonPoint {
    next: RefCell<Option<Weak<super::Point2D>>>,
    previous: RefCell<Option<Weak<super::Point2D>>>,
}

fn alive(point: &RefCell<Option<Weak<super::Point2D>>>) -> Option<PointRef> {
    point.borrow().as_ref()?.upgrade()
}

impl PolygonPoint {
    pub fn at(x: f64, y: f64) -> PointRef {
        TriangulationPoint::made(x, y, VERTEX_CODE_DEFAULT_PRECISION, Some(Self::default()))
    }

    pub fn next(&self) -> Option<PointRef> {
        alive(&self.next)
    }

    pub fn set_next(&self, value: Option<&PointRef>) {
        self.next.replace(value.map(Rc::downgrade));
    }

    pub fn previous(&self) -> Option<PointRef> {
        alive(&self.previous)
    }

    pub fn set_previous(&self, value: Option<&PointRef>) {
        self.previous.replace(value.map(Rc::downgrade));
    }
}

impl super::Point2D {
    pub fn as_polygon_point(&self) -> Result<&PolygonPoint> {
        self.as_triangulation_point()?.polygon.as_ref().ok_or(Exception::NullReference)
    }
}

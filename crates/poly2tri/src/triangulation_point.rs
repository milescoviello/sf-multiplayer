use std::cell::{Cell, RefCell};
use std::rc::Rc;

use super::exception::Result;
use super::math_util::MathUtil;
use super::{DTSweepConstraint, Point2D, PointRef, PolygonPoint};

pub const VERTEX_CODE_DEFAULT_PRECISION: f64 = 5.0;

#[derive(Debug)]
pub struct TriangulationPoint {
    vertex_code: Cell<u32>,
    edges: RefCell<Option<Vec<Rc<DTSweepConstraint>>>>,
    pub(super) polygon: Option<PolygonPoint>,
}

impl TriangulationPoint {
    pub fn at(x: f64, y: f64) -> PointRef {
        Self::with_precision(x, y, VERTEX_CODE_DEFAULT_PRECISION)
    }

    pub fn with_precision(x: f64, y: f64, precision: f64) -> PointRef {
        Self::made(x, y, precision, None)
    }

    pub(super) fn made(x: f64, y: f64, precision: f64, polygon: Option<PolygonPoint>) -> PointRef {
        let vertex_code = Cell::new(Self::create_vertex_code(x, y, precision));
        let own = Self { vertex_code, edges: RefCell::new(None), polygon };
        Rc::new(Point2D { mx: Cell::new(x), my: Cell::new(y), triangulation: Some(own) })
    }

    fn code_again(&self, point: &Point2D) {
        self.vertex_code.set(Self::create_vertex_code(point.x(), point.y(), VERTEX_CODE_DEFAULT_PRECISION));
    }

    pub(super) fn set_x(&self, point: &Point2D, value: f64) {
        if is_another(value, point.mx.replace(value)) {
            self.code_again(point);
        }
    }

    pub(super) fn set_y(&self, point: &Point2D, value: f64) {
        if is_another(value, point.my.replace(value)) {
            self.code_again(point);
        }
    }

    pub(super) fn set(&self, point: &Point2D, x: f64, y: f64) {
        let (before_x, before_y) = (point.mx.replace(x), point.my.replace(y));
        if is_another(x, before_x) || is_another(y, before_y) {
            self.code_again(point);
        }
    }

    pub fn vertex_code(&self) -> u32 {
        self.vertex_code.get()
    }

    pub fn get_hash_code(&self) -> i32 {
        self.vertex_code() as i32
    }

    pub fn edges(&self) -> Vec<Rc<DTSweepConstraint>> {
        self.edges.borrow().clone().unwrap_or_default()
    }

    pub fn has_edges(&self) -> bool {
        self.edges.borrow().is_some()
    }

    pub fn create_vertex_code(x: f64, y: f64, precision: f64) -> u32 {
        let [x, y] = [x, y].map(|value| (MathUtil::round_with_precision(value, precision) as f32).to_le_bytes());
        MathUtil::jenkins32_hash(&y, MathUtil::jenkins32_hash(&x, 0))
    }

    pub fn add_edge(&self, edge: Rc<DTSweepConstraint>) {
        self.edges.borrow_mut().get_or_insert_default().push(edge);
    }
}

fn is_another(value: f64, before: f64) -> bool {
    value.partial_cmp(&before) != Some(std::cmp::Ordering::Equal)
}

impl Point2D {
    pub fn as_triangulation_point(&self) -> Result<&TriangulationPoint> {
        self.triangulation.as_ref().ok_or(super::Exception::NullReference)
    }

    pub fn has_edge(&self, p: Option<&Self>) -> bool {
        self.get_edge(p).is_some()
    }

    pub fn get_edge(&self, p: Option<&Self>) -> Option<Rc<DTSweepConstraint>> {
        let edges = self.triangulation.as_ref()?.edges();
        let p = p.filter(|p| !p.equals(self) && !edges.is_empty())?;
        edges.into_iter().find(|edge| {
            let (start, end) = (edge.p(), edge.q());
            start.equals(self) && end.equals(p) || start.equals(p) && end.equals(self)
        })
    }
}

use std::cell::Cell;
use std::cmp::Ordering;
use std::fmt;
use std::ops::{Add, Div, Mul, Neg, Sub};
use std::rc::Rc;

use sf_runtime::{double_to_string, identity_hash, math};

use super::TriangulationPoint;
use super::math_util::MathUtil;

pub type PointRef = Rc<Point2D>;

#[derive(Debug)]
pub struct Point2D {
    pub(super) mx: Cell<f64>,
    pub(super) my: Cell<f64>,
    pub(super) triangulation: Option<TriangulationPoint>,
}

impl Point2D {
    pub fn get_hash_code(&self) -> i32 {
        identity_hash(self)
    }

    pub fn new(x: f64, y: f64) -> Self {
        Self { mx: Cell::new(x), my: Cell::new(y), triangulation: None }
    }

    pub fn origin() -> Self {
        Self::new(0.0, 0.0)
    }

    pub fn copy_of(p: &Self) -> Self {
        Self::new(p.x(), p.y())
    }

    pub fn x(&self) -> f64 {
        self.mx.get()
    }

    pub fn y(&self) -> f64 {
        self.my.get()
    }

    pub fn set_x(&self, value: f64) {
        match &self.triangulation {
            Some(own) => own.set_x(self, value),
            None => self.mx.set(value),
        }
    }

    pub fn set_y(&self, value: f64) {
        match &self.triangulation {
            Some(own) => own.set_y(self, value),
            None => self.my.set(value),
        }
    }

    pub fn xf(&self) -> f32 {
        self.x() as f32
    }

    pub fn yf(&self) -> f32 {
        self.y() as f32
    }

    /// The lists of the runtime ask `Equals(object)`, which compares the codes of points for a triangulation.
    pub fn equals_object(&self, other: &Self) -> bool {
        match (&self.triangulation, &other.triangulation) {
            (Some(own), Some(other)) => own.vertex_code() == other.vertex_code(),
            _ => self.equals(other),
        }
    }

    pub fn equals(&self, p: &Self) -> bool {
        self.equals_within(p, 0.0)
    }

    pub fn equals_within(&self, p: &Self, epsilon: f64) -> bool {
        MathUtil::are_values_equal_within(self.x(), p.x(), epsilon)
            && MathUtil::are_values_equal_within(self.y(), p.y(), epsilon)
    }

    pub fn compare_to(&self, other: &Self) -> Ordering {
        let of = |own: f64, other: f64| own.partial_cmp(&other).unwrap_or(Ordering::Equal);
        of(self.y(), other.y()).then(of(self.x(), other.x()))
    }

    pub fn set(&self, x: f64, y: f64) {
        if let Some(own) = &self.triangulation {
            own.set(self, x, y);
        } else {
            self.set_x(x);
            self.set_y(y);
        }
    }

    pub fn set_to(&self, p: &Self) {
        self.set_x(p.x());
        self.set_y(p.y());
    }

    pub fn add(&self, p: &Self) {
        self.set_x(self.x() + p.x());
        self.set_y(self.y() + p.y());
    }

    pub fn add_scalar(&self, scalar: f64) {
        self.set_x(self.x() + scalar);
        self.set_y(self.y() + scalar);
    }

    pub fn subtract(&self, p: &Self) {
        self.set_x(self.x() - p.x());
        self.set_y(self.y() - p.y());
    }

    pub fn subtract_scalar(&self, scalar: f64) {
        self.set_x(self.x() - scalar);
        self.set_y(self.y() - scalar);
    }

    pub fn multiply(&self, p: &Self) {
        self.set_x(self.x() * p.x());
        self.set_y(self.y() * p.y());
    }

    pub fn multiply_scalar(&self, scalar: f64) {
        self.set_x(self.x() * scalar);
        self.set_y(self.y() * scalar);
    }

    pub fn divide(&self, p: &Self) {
        self.set_x(self.x() / p.x());
        self.set_y(self.y() / p.y());
    }

    pub fn divide_scalar(&self, scalar: f64) {
        self.set_x(self.x() / scalar);
        self.set_y(self.y() / scalar);
    }

    pub fn negate(&self) {
        self.set_x(-self.x());
        self.set_y(-self.y());
    }

    pub fn magnitude(&self) -> f64 {
        self.magnitude_squared().sqrt()
    }

    pub fn magnitude_squared(&self) -> f64 {
        self.x() * self.x() + self.y() * self.y()
    }

    pub fn magnitude_reciprocal(&self) -> f64 {
        1.0 / self.magnitude()
    }

    pub fn normalize(&self) {
        self.multiply_scalar(self.magnitude_reciprocal());
    }

    pub fn dot(&self, p: &Self) -> f64 {
        self.x() * p.x() + self.y() * p.y()
    }

    pub fn cross(&self, p: &Self) -> f64 {
        self.x() * p.y() - self.y() * p.x()
    }

    pub fn clamp(&self, low: &Self, high: &Self) {
        self.set_x(MathUtil::max(low.x(), MathUtil::min(self.x(), high.x())));
        self.set_y(MathUtil::max(low.y(), MathUtil::min(self.y(), high.y())));
    }

    pub fn abs(&self) {
        self.set_x(self.x().abs());
        self.set_y(self.y().abs());
    }

    pub fn reciprocal(&self) {
        if self.x() != 0.0 && self.y() != 0.0 {
            self.set_x(1.0 / self.x());
            self.set_y(1.0 / self.y());
        }
    }

    pub fn translate(&self, vector: &Self) {
        self.add(vector);
    }

    pub fn translate_by(&self, x: f64, y: f64) {
        self.set_x(self.x() + x);
        self.set_y(self.y() + y);
    }

    pub fn scale(&self, vector: &Self) {
        self.multiply(vector);
    }

    pub fn scale_scalar(&self, scalar: f64) {
        self.multiply_scalar(scalar);
    }

    pub fn scale_by(&self, x: f64, y: f64) {
        self.set_x(self.x() * x);
        self.set_y(self.y() * y);
    }

    pub fn rotate(&self, radians: f64) {
        let (sin, cos) = (math::sin(radians), math::cos(radians));
        let (x, y) = (self.x(), self.y());
        self.set_x(x * cos - y * sin);
        self.set_y(x * sin + y * cos);
    }

    pub fn rotate_degrees(&self, degrees: f64) {
        self.rotate(degrees * std::f64::consts::PI / 180.0);
    }

    pub fn clamped(a: &Self, low: &Self, high: &Self) -> Self {
        let point = Self::copy_of(a);
        point.clamp(low, high);
        point
    }

    pub fn min(a: &Self, b: &Self) -> Self {
        Self::new(MathUtil::min(a.x(), b.x()), MathUtil::min(a.y(), b.y()))
    }

    pub fn max(a: &Self, b: &Self) -> Self {
        Self::new(MathUtil::max(a.x(), b.x()), MathUtil::max(a.y(), b.y()))
    }

    pub fn abs_of(a: &Self) -> Self {
        Self::new(a.x().abs(), a.y().abs())
    }

    pub fn reciprocal_of(a: &Self) -> Self {
        Self::new(1.0 / a.x(), 1.0 / a.y())
    }

    pub fn perpendicular(lhs: &Self, scalar: f64) -> Self {
        Self::new(lhs.y() * scalar, lhs.x() * -scalar)
    }

    pub fn perpendicular_from(scalar: f64, rhs: &Self) -> Self {
        Self::new(-scalar * rhs.y(), scalar * rhs.x())
    }

    fn changed(&self, change: impl FnOnce(&Self)) -> Self {
        let point = Self::copy_of(self);
        change(&point);
        point
    }
}

impl fmt::Display for Point2D {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "[{},{}]", double_to_string(self.x()), double_to_string(self.y()))?;
        self.triangulation.iter().try_for_each(|own| write!(f, ":{{{}}}", own.vertex_code()))
    }
}

impl PartialEq for Point2D {
    fn eq(&self, other: &Self) -> bool {
        self.equals(other)
    }
}

impl PartialOrd for Point2D {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.compare_to(other))
    }
}

macro_rules! operators {
    ($($operator:ident $function:ident $points:ident $scalar:ident),*) => {$(
        impl $operator<&Point2D> for &Point2D {
            type Output = Point2D;
            fn $function(self, rhs: &Point2D) -> Point2D {
                self.changed(|point| point.$points(rhs))
            }
        }

        impl $operator<f64> for &Point2D {
            type Output = Point2D;
            fn $function(self, scalar: f64) -> Point2D {
                self.changed(|point| point.$scalar(scalar))
            }
        }
    )*};
}

operators!(
    Add add add add_scalar,
    Sub sub subtract subtract_scalar,
    Mul mul multiply multiply_scalar,
    Div div divide divide_scalar
);

impl Mul<&Point2D> for f64 {
    type Output = Point2D;
    fn mul(self, lhs: &Point2D) -> Point2D {
        lhs * self
    }
}

impl Neg for &Point2D {
    type Output = Point2D;
    fn neg(self) -> Point2D {
        self.changed(Point2D::negate)
    }
}

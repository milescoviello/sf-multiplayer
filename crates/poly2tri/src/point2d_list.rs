use std::fmt::{self, Write};
use std::ops::{BitOr, BitOrAssign};
use std::rc::Rc;

use sf_runtime::math;

use super::exception::{Exception, Result};
use super::math_util::{EPSILON, MathUtil};
use super::{Orientation, Point2D, Point2DEnumerator, PointRef, Rect2D, TriangulationUtil};

pub const MAX_POLYGON_VERTICES: usize = 100_000;
pub const LINEAR_SLOP: f64 = 0.005;
pub const ANGULAR_SLOP: f64 = 1.0 / (90.0 * std::f64::consts::PI);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WindingOrderType {
    Cw,
    Ccw,
    #[default]
    Unknown,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PolygonError(pub u32);

impl PolygonError {
    pub const NONE: Self = Self(0);
    pub const NOT_ENOUGH_VERTICES: Self = Self(1);
    pub const NOT_CONVEX: Self = Self(2);
    pub const NOT_SIMPLE: Self = Self(4);
    pub const AREA_TOO_SMALL: Self = Self(8);
    pub const SIDES_TOO_CLOSE_TO_PARALLEL: Self = Self(0x10);
    pub const TOO_THIN: Self = Self(0x20);
    pub const DEGENERATE: Self = Self(0x40);
    pub const UNKNOWN: Self = Self(0x4000_0000);

    pub fn has(self, error: Self) -> bool {
        self.0 & error.0 == error.0
    }

    pub fn get_error_string(self) -> String {
        if self == Self::NONE {
            return "No errors.\n".into();
        }
        let mut text = String::new();
        let mut say = |error: Self, name: &str, what: &str| {
            if self.has(error) {
                writeln!(text, "{name}: {what}").expect("a string takes every text");
            }
        };
        let vertices = format!("must have between 3 and {MAX_POLYGON_VERTICES} vertices.");
        say(Self::NOT_ENOUGH_VERTICES, "NotEnoughVertices", &vertices);
        say(Self::NOT_CONVEX, "NotConvex", "Polygon is not convex.");
        say(Self::NOT_SIMPLE, "NotSimple", "Polygon is not simple (i.e. it intersects itself).");
        say(Self::AREA_TOO_SMALL, "AreaTooSmall", "Polygon's area is too small.");
        say(Self::SIDES_TOO_CLOSE_TO_PARALLEL, "SidesTooCloseToParallel", "Polygon's sides are too close to parallel.");
        say(Self::TOO_THIN, "TooThin", "Polygon is too thin or core shape generation would move edge past centroid.");
        say(
            Self::DEGENERATE,
            "Degenerate",
            "Polygon is degenerate (contains collinear points or duplicate coincident points).",
        );
        say(Self::UNKNOWN, "Unknown", "Unknown Polygon error!.");
        text
    }
}

impl BitOr for PolygonError {
    type Output = Self;
    fn bitor(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

impl BitOrAssign for PolygonError {
    fn bitor_assign(&mut self, other: Self) {
        self.0 |= other.0;
    }
}

#[derive(Clone, Debug)]
pub struct Point2DList {
    pub(super) points: Vec<PointRef>,
    pub(super) bounding_box: Rect2D,
    pub(super) winding_order: WindingOrderType,
    pub(super) epsilon: f64,
}

impl Default for Point2DList {
    fn default() -> Self {
        let bounding_box = Rect2D::default();
        Self { points: Vec::new(), bounding_box, winding_order: WindingOrderType::Unknown, epsilon: EPSILON }
    }
}

fn direction(area: f64) -> WindingOrderType {
    if area < 0.0 {
        WindingOrderType::Cw
    } else if area > 0.0 {
        WindingOrderType::Ccw
    } else {
        WindingOrderType::Unknown
    }
}

pub(super) fn winding_order_of(points: &[PointRef]) -> WindingOrderType {
    direction(signed_area(points))
}

fn signed_area(points: &[PointRef]) -> f64 {
    let mut area = 0.0;
    for (index, point) in points.iter().enumerate() {
        let next = &points[(index + 1) % points.len()];
        area += point.x() * next.y();
        area -= point.y() * next.x();
    }
    area / 2.0
}

impl Point2DList {
    pub fn of(points: &[PointRef]) -> Self {
        let mut own = Self::default();
        own.put_range(points.iter().cloned(), WindingOrderType::Unknown);
        own
    }

    pub fn points(&self) -> &[PointRef] {
        &self.points
    }

    pub fn bounding_box(&self) -> &Rect2D {
        &self.bounding_box
    }

    pub fn winding_order(&self) -> WindingOrderType {
        self.winding_order
    }

    pub fn set_winding_order(&mut self, value: WindingOrderType) {
        if self.winding_order == WindingOrderType::Unknown {
            self.winding_order = self.calculate_winding_order();
        }
        if value != self.winding_order {
            self.points.reverse();
            self.winding_order = value;
        }
    }

    pub fn epsilon(&self) -> f64 {
        self.epsilon
    }

    pub fn item(&self, index: usize) -> Result<PointRef> {
        self.points.get(index).cloned().ok_or(Exception::ArgumentOutOfRange)
    }

    pub fn set_item(&mut self, index: usize, value: PointRef) -> Result<()> {
        *self.points.get_mut(index).ok_or(Exception::ArgumentOutOfRange)? = value;
        Ok(())
    }

    pub fn count(&self) -> usize {
        self.points.len()
    }

    pub fn get_enumerator(&self) -> Point2DEnumerator<'_> {
        Point2DEnumerator::new(&self.points)
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn index_of(&self, p: &Point2D) -> Option<usize> {
        self.points.iter().position(|point| point.equals_object(p))
    }

    pub(super) fn put_in(&mut self, p: PointRef, index: Option<usize>) -> Result<()> {
        match index {
            None => self.points.push(p),
            Some(index) if index <= self.points.len() => self.points.insert(index, p),
            Some(_) => return Err(Exception::ArgumentOutOfRange),
        }
        Ok(())
    }

    pub(super) fn put(&mut self, p: &PointRef, index: Option<usize>, calculate: bool) -> Result<()> {
        self.put_in(p.clone(), index)?;
        self.bounding_box.add_point(p);
        if calculate {
            self.find_the_winding_order();
            self.epsilon = self.calculate_epsilon();
        }
        Ok(())
    }

    fn find_the_winding_order(&mut self) {
        if self.winding_order == WindingOrderType::Unknown {
            self.winding_order = self.calculate_winding_order();
        }
    }

    pub(super) fn is_turned_by(&mut self, winding_order: WindingOrderType) -> bool {
        if self.winding_order == WindingOrderType::Unknown && self.points.is_empty() {
            self.winding_order = winding_order;
        }
        ![self.winding_order, winding_order].contains(&WindingOrderType::Unknown) && self.winding_order != winding_order
    }

    pub(super) fn put_range(&mut self, points: impl Iterator<Item = PointRef>, order: WindingOrderType) {
        let is_turned = self.is_turned_by(order);
        let count = self.points.len();
        for point in points {
            self.bounding_box.add_point(&point);
            self.points.insert(if is_turned { count } else { self.points.len() }, point);
        }
        if order == WindingOrderType::Unknown {
            self.find_the_winding_order();
        }
        self.epsilon = self.calculate_epsilon();
    }

    pub(super) fn finish_the_range(&mut self) {
        self.find_the_winding_order();
        self.epsilon = self.calculate_epsilon();
    }

    fn measure_again(&mut self) {
        self.calculate_bounds();
        self.epsilon = self.calculate_epsilon();
    }

    pub(super) fn take_out(&mut self, p: &Point2D) -> bool {
        let Some(index) = self.index_of(p) else { return false };
        self.points.remove(index);
        self.measure_again();
        true
    }

    pub(super) fn take_out_range(&mut self, start: usize, count: usize) {
        if start < self.points.len() {
            self.points.drain(start..start + count);
            self.measure_again();
        }
    }

    pub(super) fn take_out_checked_range(&mut self, start: usize, count: usize) -> Result<()> {
        if start < self.points.len() && start + count > self.points.len() {
            return Err(Exception::Argument);
        }
        if count > 0 {
            self.take_out_range(start, count);
        }
        Ok(())
    }

    pub fn contains(&self, p: &Point2D) -> bool {
        self.index_of(p).is_some()
    }

    pub fn copy_to(&self, array: &mut [Option<PointRef>], array_index: usize) {
        for (place, point) in array.iter_mut().skip(array_index).zip(&self.points) {
            *place = Some(point.clone());
        }
    }

    pub fn calculate_bounds(&mut self) {
        self.bounding_box.clear();
        for point in &self.points {
            self.bounding_box.add_point(point);
        }
    }

    pub fn calculate_epsilon(&self) -> f64 {
        MathUtil::max(MathUtil::min(self.bounding_box.width(), self.bounding_box.height()) * 0.001, EPSILON)
    }

    pub fn calculate_winding_order(&self) -> WindingOrderType {
        winding_order_of(&self.points)
    }

    pub fn next_index(&self, index: usize) -> usize {
        if index + 1 == self.points.len() { 0 } else { index + 1 }
    }

    pub fn previous_index(&self, index: usize) -> usize {
        if index == 0 { self.points.len() - 1 } else { index - 1 }
    }

    pub fn get_signed_area(&self) -> f64 {
        signed_area(&self.points)
    }

    pub fn get_area(&self) -> f64 {
        let area = signed_area(&self.points);
        if area < 0.0 { -area } else { area }
    }

    pub fn get_centroid(&self) -> Point2D {
        let mut centroid = Point2D::origin();
        let mut area = 0.0;
        let origin = Point2D::origin();
        for (index, point) in self.points.iter().enumerate() {
            let next = &*self.points[self.next_index(index)];
            let part = 0.5 * (&**point - &origin).cross(&(next - &origin));
            area += part;
            centroid = &centroid + &(part * (1.0 / 3.0) * &(&(&origin + &**point) + next));
        }
        &centroid * (1.0 / area)
    }

    pub fn translate(&mut self, vector: &Point2D) {
        for point in &mut self.points {
            *point = Rc::new(&**point + vector);
        }
    }

    pub fn scale(&mut self, value: &Point2D) {
        for point in &mut self.points {
            *point = Rc::new(&**point * value);
        }
    }

    pub fn rotate(&self, radians: f64) {
        let (sin, cos) = (math::sin(radians), math::cos(radians));
        for point in &self.points {
            let x = point.x();
            point.set_x(x * cos - point.y() * sin);
            point.set_y(x * sin + point.y() * cos);
        }
    }

    pub fn is_degenerate(&self) -> bool {
        self.points.len() >= 3
            && self.points.iter().enumerate().any(|(index, point)| {
                let before = self.previous_index(index);
                let [first, second] = [self.previous_index(before), before].map(|index| &self.points[index]);
                second.equals_within(point, self.epsilon)
                    || TriangulationUtil::orient2d(first, second, point) == Orientation::Collinear
            })
    }

    pub fn is_convex(&self) -> bool {
        let turns_left = |index: usize| {
            let point = &self.points[index];
            let [before, after] = [self.previous_index(index), self.next_index(index)].map(|index| &self.points[index]);
            let (to_x, to_y) = (point.x() - before.x(), point.y() - before.y());
            let (from_x, from_y) = (after.x() - point.x(), after.y() - point.y());
            to_x * from_y - from_x * to_y >= 0.0
        };
        (1..self.points.len()).all(|index| turns_left(index) == turns_left(0))
    }

    pub fn is_simple(&self) -> bool {
        let edge = |index: usize| [&*self.points[index], &*self.points[self.next_index(index)]];
        (0..self.points.len()).all(|one| {
            (one + 1..self.points.len())
                .all(|other| !TriangulationUtil::lines_intersect2d(edge(one), edge(other), None, self.epsilon))
        })
    }

    pub fn check_polygon(&mut self) -> PolygonError {
        let mut error = PolygonError::NONE;
        if !(3..=MAX_POLYGON_VERTICES).contains(&self.points.len()) {
            return PolygonError::NOT_ENOUGH_VERTICES;
        }
        if self.is_degenerate() {
            error |= PolygonError::DEGENERATE;
        }
        if !self.is_simple() {
            error |= PolygonError::NOT_SIMPLE;
        }
        if self.get_area() < EPSILON {
            error |= PolygonError::AREA_TOO_SMALL;
        }
        if error.has(PolygonError::NOT_SIMPLE) {
            return error;
        }
        let is_turned = self.winding_order == WindingOrderType::Cw;
        if is_turned {
            self.set_winding_order(WindingOrderType::Ccw);
        }
        if self.has_almost_parallel_sides() {
            error |= PolygonError::SIDES_TOO_CLOSE_TO_PARALLEL;
        }
        if is_turned {
            self.set_winding_order(WindingOrderType::Cw);
        }
        error
    }

    fn has_almost_parallel_sides(&self) -> bool {
        let normals: Vec<Point2D> = (0..self.points.len())
            .map(|index| {
                let [own, next] = [index, self.next_index(index)].map(|index| &self.points[index]);
                let normal = Point2D::perpendicular(&Point2D::new(next.x() - own.x(), next.y() - own.y()), 1.0);
                normal.normalize();
                normal
            })
            .collect();
        (0..normals.len()).any(|index| {
            let sine = normals[self.previous_index(index)].cross(&normals[index]);
            let angle = math::asin(MathUtil::clamp(sine, -1.0, 1.0)) as f32;
            f64::from(angle.abs()) <= ANGULAR_SLOP
        })
    }

    pub fn remove_duplicate_neighbor_points(&mut self) {
        let mut count = self.points.len();
        let (mut before, mut own) = (count.wrapping_sub(1), 0);
        while count > 1 && own < count {
            if self.points[before].equals(&self.points[own]) {
                self.points.remove(before.max(own));
                count -= 1;
                before = before.min(count - 1);
            } else {
                before = self.next_index(before);
                own += 1;
            }
        }
    }

    /// `from_x` takes the X of a point from the Y of the next one, as the original does.
    pub fn merge_parallel_edges(&mut self, tolerance: f64) {
        let count = self.points.len();
        if count <= 3 {
            return;
        }
        let mut left = count;
        let mut is_merged = vec![false; count];
        for (index, is_merged) in is_merged.iter_mut().enumerate() {
            let [before, own, after] =
                [self.previous_index(index), index, self.next_index(index)].map(|index| &self.points[index]);
            let (to_x, to_y) = (own.x() - before.x(), own.y() - before.y());
            let (from_x, from_y) = (after.y() - own.x(), after.y() - own.y());
            let to = (to_x * to_x + to_y * to_y).sqrt();
            let from = (from_x * from_x + from_y * from_y).sqrt();
            let has_both = to > 0.0 && from > 0.0;
            if !has_both && left > 3 {
                left -= 1;
            }
            let (to_x, to_y, from_x, from_y) = (to_x / to, to_y / to, from_x / from, from_y / from);
            let (cross, dot) = (to_x * from_y - from_x * to_y, to_x * from_x + to_y * from_y);
            if cross.abs() < tolerance && dot > 0.0 && left > 3 {
                *is_merged = true;
                left -= 1;
            }
        }
        if left == count || left == 0 {
            return;
        }
        let before = std::mem::take(self);
        let kept = before.points.into_iter().zip(is_merged).filter(|(_, is_merged)| !is_merged);
        self.points = kept.map(|(point, _)| point).take(left).collect();
        self.calculate_bounds();
        self.winding_order = self.calculate_winding_order();
        self.epsilon = self.calculate_epsilon();
    }

    pub fn project_to_axis(&self, axis: &Point2D) -> Result<[f64; 2]> {
        let first = axis.dot(&*self.item(0)?);
        let [mut min, mut max] = [first; 2];
        for value in self.points.iter().map(|point| point.dot(axis)) {
            if value < min {
                min = value;
            } else if value > max {
                max = value;
            }
        }
        Ok([min, max])
    }
}

impl fmt::Display for Point2DList {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for (index, point) in self.points.iter().enumerate() {
            write!(f, "{}{point}", if index > 0 { " " } else { "" })?;
        }
        Ok(())
    }
}

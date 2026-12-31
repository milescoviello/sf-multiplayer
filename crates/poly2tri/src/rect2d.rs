use sf_runtime::identity_hash;

use super::math_util::{EPSILON, MathUtil};
use super::{Point2D, TriangulationUtil};

#[derive(Clone, Copy, Debug)]
pub struct Rect2D {
    min_x: f64,
    max_x: f64,
    min_y: f64,
    max_y: f64,
}

impl Default for Rect2D {
    fn default() -> Self {
        Self { min_x: f64::MAX, max_x: f64::MIN, min_y: f64::MAX, max_y: f64::MIN }
    }
}

/// `Normalize` puts the top below the bottom, and `ContainsInclusive` and `RectsIntersect` count on that, while `Contains`
/// and `Intersects` count on the opposite. The original is like that.
impl Rect2D {
    pub fn get_hash_code(&self) -> i32 {
        identity_hash(self)
    }

    pub fn min_x(&self) -> f64 {
        self.min_x
    }

    pub fn set_min_x(&mut self, value: f64) {
        self.min_x = value;
    }

    pub fn max_x(&self) -> f64 {
        self.max_x
    }

    pub fn set_max_x(&mut self, value: f64) {
        self.max_x = value;
    }

    pub fn min_y(&self) -> f64 {
        self.min_y
    }

    pub fn set_min_y(&mut self, value: f64) {
        self.min_y = value;
    }

    pub fn max_y(&self) -> f64 {
        self.max_y
    }

    pub fn set_max_y(&mut self, value: f64) {
        self.max_y = value;
    }

    pub fn left(&self) -> f64 {
        self.min_x
    }

    pub fn set_left(&mut self, value: f64) {
        self.min_x = value;
    }

    pub fn right(&self) -> f64 {
        self.max_x
    }

    pub fn set_right(&mut self, value: f64) {
        self.max_x = value;
    }

    pub fn top(&self) -> f64 {
        self.max_y
    }

    pub fn set_top(&mut self, value: f64) {
        self.max_y = value;
    }

    pub fn bottom(&self) -> f64 {
        self.min_y
    }

    pub fn set_bottom(&mut self, value: f64) {
        self.min_y = value;
    }

    pub fn width(&self) -> f64 {
        self.right() - self.left()
    }

    pub fn height(&self) -> f64 {
        self.top() - self.bottom()
    }

    pub fn is_empty(&self) -> bool {
        is_equal(self.left(), self.right()) || is_equal(self.top(), self.bottom())
    }

    pub fn equals(&self, r: &Self) -> bool {
        self.equals_within(r, EPSILON)
    }

    pub fn equals_within(&self, r: &Self, epsilon: f64) -> bool {
        MathUtil::are_values_equal_within(self.min_x, r.min_x, epsilon)
            && MathUtil::are_values_equal(self.max_x, r.max_x)
            && MathUtil::are_values_equal_within(self.min_y, r.min_y, epsilon)
            && MathUtil::are_values_equal_within(self.max_y, r.max_y, epsilon)
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn set(&mut self, x_min: f64, x_max: f64, y_min: f64, y_max: f64) {
        *self = Self { min_x: x_min, max_x: x_max, min_y: y_min, max_y: y_max };
        self.normalize();
    }

    pub fn set_to(&mut self, b: &Self) {
        *self = *b;
    }

    pub fn set_size(&mut self, w: f64, h: f64) {
        self.set_right(self.left() + w);
        self.set_top(self.bottom() + h);
    }

    pub fn contains(&self, x: f64, y: f64) -> bool {
        x > self.left() && y > self.bottom() && x < self.right() && y < self.top()
    }

    pub fn contains_point(&self, p: &Point2D) -> bool {
        self.contains(p.x(), p.y())
    }

    pub fn contains_rect(&self, r: &Self) -> bool {
        self.left() < r.left() && self.right() > r.right() && self.top() < r.top() && self.bottom() > r.bottom()
    }

    pub fn contains_inclusive(&self, x: f64, y: f64) -> bool {
        x >= self.left() && y >= self.top() && x <= self.right() && y <= self.bottom()
    }

    pub fn contains_inclusive_within(&self, x: f64, y: f64, epsilon: f64) -> bool {
        x + epsilon >= self.left()
            && y + epsilon >= self.top()
            && x - epsilon <= self.right()
            && y - epsilon <= self.bottom()
    }

    pub fn contains_point_inclusive(&self, p: &Point2D) -> bool {
        self.contains_inclusive(p.x(), p.y())
    }

    pub fn contains_point_inclusive_within(&self, p: &Point2D, epsilon: f64) -> bool {
        self.contains_inclusive_within(p.x(), p.y(), epsilon)
    }

    pub fn contains_rect_inclusive(&self, r: &Self) -> bool {
        self.left() <= r.left() && self.right() >= r.right() && self.top() <= r.top() && self.bottom() >= r.bottom()
    }

    pub fn contains_rect_inclusive_within(&self, r: &Self, epsilon: f64) -> bool {
        self.left() - epsilon <= r.left()
            && self.right() + epsilon >= r.right()
            && self.top() - epsilon <= r.top()
            && self.bottom() + epsilon >= r.bottom()
    }

    pub fn intersects(&self, r: &Self) -> bool {
        self.right() > r.left() && self.left() < r.right() && self.bottom() < r.top() && self.top() > r.bottom()
    }

    pub fn get_center(&self) -> Point2D {
        Point2D::new(f64::midpoint(self.left(), self.right()), f64::midpoint(self.bottom(), self.top()))
    }

    pub fn is_normalized(&self) -> bool {
        self.right() >= self.left() && self.bottom() <= self.top()
    }

    pub fn normalize(&mut self) {
        if self.left() > self.right() {
            MathUtil::swap(&mut self.min_x, &mut self.max_x);
        }
        if self.bottom() < self.top() {
            MathUtil::swap(&mut self.min_y, &mut self.max_y);
        }
    }

    pub fn add_point(&mut self, p: &Point2D) {
        self.min_x = MathUtil::min(self.min_x, p.x());
        self.max_x = MathUtil::max(self.max_x, p.x());
        self.min_y = MathUtil::min(self.min_y, p.y());
        self.max_y = MathUtil::max(self.max_y, p.y());
    }

    pub fn inflate(&mut self, w: f64, h: f64) {
        self.inflate_sides([w, h, w, h]);
    }

    pub fn inflate_sides(&mut self, [left, top, right, bottom]: [f64; 4]) {
        self.set_left(self.left() - left);
        self.set_top(self.top() + top);
        self.set_right(self.right() + right);
        self.set_bottom(self.bottom() - bottom);
    }

    pub fn offset(&mut self, w: f64, h: f64) {
        self.set_left(self.left() + w);
        self.set_top(self.top() + h);
        self.set_right(self.right() + w);
        self.set_bottom(self.bottom() + h);
    }

    pub fn set_position(&mut self, x: f64, y: f64) {
        let (width, height) = (self.right() - self.left(), self.bottom() - self.top());
        self.set_left(x);
        self.set_bottom(y);
        self.set_right(x + width);
        self.set_top(y + height);
    }

    pub fn intersection(&mut self, r1: &Self, r2: &Self) -> bool {
        if !TriangulationUtil::rects_intersect(r1, r2) {
            *self = Self { min_x: 0.0, max_x: 0.0, min_y: 0.0, max_y: 0.0 };
            return false;
        }
        self.set_left(if r1.left() > r2.left() { r1.left() } else { r2.left() });
        self.set_top(if r1.top() < r2.top() { r1.top() } else { r2.top() });
        self.set_right(if r1.right() < r2.right() { r1.right() } else { r2.right() });
        self.set_bottom(if r1.bottom() > r2.bottom() { r1.bottom() } else { r2.bottom() });
        true
    }

    pub fn union(&mut self, r1: &Self, r2: &Self) {
        if r2.is_empty() {
            return self.set_to(r1);
        }
        if r1.is_empty() {
            return self.set_to(r2);
        }
        self.set_left(if r1.left() < r2.left() { r1.left() } else { r2.left() });
        self.set_top(if r1.top() > r2.top() { r1.top() } else { r2.top() });
        self.set_right(if r1.right() > r2.right() { r1.right() } else { r2.right() });
        self.set_bottom(if r1.bottom() < r2.bottom() { r1.bottom() } else { r2.bottom() });
    }
}

fn is_equal(one: f64, other: f64) -> bool {
    one.partial_cmp(&other) == Some(std::cmp::Ordering::Equal)
}

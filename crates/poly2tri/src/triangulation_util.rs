use super::math_util::{EPSILON, MathUtil};
use super::{Point2D, Rect2D};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Orientation {
    Cw,
    Ccw,
    Collinear,
}

#[derive(Clone, Copy, Debug)]
pub struct LineRules {
    pub first_is_segment: bool,
    pub second_is_segment: bool,
    pub coincident_end_point_collisions: bool,
}

pub struct TriangulationUtil;

impl TriangulationUtil {
    pub fn smart_incircle(pa: &Point2D, pb: &Point2D, pc: &Point2D, pd: &Point2D) -> bool {
        let (adx, ady) = (pa.x() - pd.x(), pa.y() - pd.y());
        let (bdx, bdy) = (pb.x() - pd.x(), pb.y() - pd.y());
        let oabd = adx * bdy - bdx * ady;
        if oabd <= 0.0 {
            return false;
        }
        let (cdx, cdy) = (pc.x() - pd.x(), pc.y() - pd.y());
        let ocad = cdx * ady - adx * cdy;
        if ocad <= 0.0 {
            return false;
        }
        let (bdxcdy, cdxbdy) = (bdx * cdy, cdx * bdy);
        let a_lift = adx * adx + ady * ady;
        let b_lift = bdx * bdx + bdy * bdy;
        let c_lift = cdx * cdx + cdy * cdy;
        a_lift * (bdxcdy - cdxbdy) + b_lift * ocad + c_lift * oabd > 0.0
    }

    pub fn in_scan_area(pa: &Point2D, pb: &Point2D, pc: &Point2D, pd: &Point2D) -> bool {
        let (adx, ady) = (pa.x() - pd.x(), pa.y() - pd.y());
        let (bdx, bdy) = (pb.x() - pd.x(), pb.y() - pd.y());
        if adx * bdy - bdx * ady <= 0.0 {
            return false;
        }
        let (cdx, cdy) = (pc.x() - pd.x(), pc.y() - pd.y());
        let ocad = cdx * ady - adx * cdy;
        ocad > 0.0 || ocad.is_nan()
    }

    pub fn orient2d(pa: &Point2D, pb: &Point2D, pc: &Point2D) -> Orientation {
        let left = (pa.x() - pc.x()) * (pb.y() - pc.y());
        let right = (pa.y() - pc.y()) * (pb.x() - pc.x());
        let val = left - right;
        if val > -EPSILON && val < EPSILON {
            Orientation::Collinear
        } else if val > 0.0 {
            Orientation::Ccw
        } else {
            Orientation::Cw
        }
    }

    pub fn point_in_bounding_box([x_min, x_max, y_min, y_max]: [f64; 4], p: &Point2D) -> bool {
        p.x() > x_min && p.x() < x_max && p.y() > y_min && p.y() < y_max
    }

    pub fn point_on_line_segment2d(line_start: &Point2D, line_end: &Point2D, p: &Point2D, epsilon: f64) -> bool {
        let [start, end, at] = [line_start, line_end, p].map(|point| [point.x(), point.y()]);
        Self::place_on_line_segment2d(start, end, at, epsilon)
    }

    pub fn place_on_line_segment2d([x1, y1]: [f64; 2], [x2, y2]: [f64; 2], [x, y]: [f64; 2], epsilon: f64) -> bool {
        if !MathUtil::is_value_between(x, x1, x2, epsilon) || !MathUtil::is_value_between(y, y1, y2, epsilon) {
            return false;
        }
        if MathUtil::are_values_equal_within(x2 - x1, 0.0, epsilon) {
            return true;
        }
        let slope = (y2 - y1) / (x2 - x1);
        let y_intercept = -slope * x1 + y1;
        MathUtil::are_values_equal_within(y - (slope * x + y_intercept), 0.0, epsilon)
    }

    pub fn rects_intersect(r1: &Rect2D, r2: &Rect2D) -> bool {
        r1.right() > r2.left() && r1.left() < r2.right() && r1.bottom() > r2.top() && r1.top() < r2.bottom()
    }

    pub fn lines_intersect2d_by(
        [start0, end0]: [&Point2D; 2],
        [start1, end1]: [&Point2D; 2],
        rules: LineRules,
        intersection_pt: Option<&Point2D>,
        epsilon: f64,
    ) -> bool {
        let d = (end0.x() - start0.x()) * (start1.y() - end1.y()) - (start1.x() - end1.x()) * (end0.y() - start0.y());
        if d.abs() < epsilon {
            return false;
        }
        let d0 =
            (start1.x() - start0.x()) * (start1.y() - end1.y()) - (start1.x() - end1.x()) * (start1.y() - start0.y());
        let d1 =
            (end0.x() - start0.x()) * (start1.y() - start0.y()) - (start1.x() - start0.x()) * (end0.y() - start0.y());
        let kross = 1.0 / d;
        let (t0, t1) = (d0 * kross, d1 * kross);
        let is_on = |is_segment: bool, t: f64| !is_segment || (0.0..=1.0).contains(&t);
        let is_no_end = |t: f64| !MathUtil::are_values_equal_within(0.0, t, epsilon);
        if !is_on(rules.first_is_segment, t0)
            || !is_on(rules.second_is_segment, t1)
            || !(rules.coincident_end_point_collisions || is_no_end(t0) && is_no_end(t1))
        {
            return false;
        }
        if let Some(point) = intersection_pt {
            point.set_x(start0.x() + t0 * (end0.x() - start0.x()));
            point.set_y(start0.y() + t0 * (end0.y() - start0.y()));
        }
        true
    }

    pub fn lines_intersect2d(
        first: [&Point2D; 2],
        second: [&Point2D; 2],
        intersection_pt: Option<&Point2D>,
        epsilon: f64,
    ) -> bool {
        let rules =
            LineRules { first_is_segment: true, second_is_segment: true, coincident_end_point_collisions: false };
        Self::lines_intersect2d_by(first, second, rules, intersection_pt, epsilon)
    }

    pub fn li2d_dot_product(v0: &Point2D, v1: &Point2D) -> f64 {
        v0.x() * v1.x() + v0.y() * v1.y()
    }

    pub fn rays_intersect2d(
        [origin0, vector0]: [&Point2D; 2],
        [origin1, vector1]: [&Point2D; 2],
        intersection: Option<&Point2D>,
    ) -> bool {
        const EPSILON: f64 = 0.01;
        let Some(intersection) = intersection else {
            return (vector1.x() - vector0.x()).abs() > EPSILON && (vector1.y() - vector0.y()).abs() > EPSILON;
        };
        let between = Point2D::new(origin1.x() - origin0.x(), origin1.y() - origin0.y());
        let across = Point2D::new(-vector1.y(), vector1.x());
        let denominator = Self::li2d_dot_product(vector0, &across);
        if denominator.abs() < EPSILON {
            return false;
        }
        let along = Self::li2d_dot_product(&between, &across) / denominator;
        intersection.set_x(origin0.x() + vector0.x() * along);
        intersection.set_y(origin0.y() + vector0.y() * along);
        true
    }
}

use std::cmp::Ordering;

use super::Point2D;

pub struct DTSweepPointComparator;

impl DTSweepPointComparator {
    pub fn compare(p1: &Point2D, p2: &Point2D) -> Ordering {
        p1.compare_to(p2)
    }
}

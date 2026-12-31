use super::exception::Result;
use super::{Orientation, Point2D, Point2DList, PointRef, TriangulationUtil, WindingOrderType};

pub trait PointList {
    fn list(&self) -> &Point2DList;

    fn list_mut(&mut self) -> &mut Point2DList;

    fn is_read_only(&self) -> bool {
        false
    }

    fn add(&mut self, p: PointRef) -> Result<()> {
        self.add_at(p, None, true)
    }

    fn add_at(&mut self, p: PointRef, index: Option<usize>, calculate: bool) -> Result<()> {
        self.list_mut().put(&p, index, calculate)
    }

    fn add_range(&mut self, l: &Point2DList) -> Result<()> {
        self.add_range_in_order(l.points(), l.winding_order())
    }

    fn add_range_in_order(&mut self, points: &[PointRef], winding_order: WindingOrderType) -> Result<()> {
        self.list_mut().put_range(points.iter().cloned(), winding_order);
        Ok(())
    }

    fn insert(&mut self, index: usize, item: PointRef) -> Result<()> {
        self.add_at(item, Some(index), true)
    }

    fn remove(&mut self, p: &Point2D) -> bool {
        self.list_mut().take_out(p)
    }

    fn remove_at(&mut self, index: usize) {
        self.list_mut().take_out_range(index, 1);
    }

    fn remove_range(&mut self, start: usize, count: usize) -> Result<()> {
        self.list_mut().take_out_checked_range(start, count)
    }

    fn simplify(&mut self) {
        self.simplify_by(0.0);
    }

    fn simplify_by(&mut self, bias: f64) {
        if self.list().count() < 3 {
            return;
        }
        let (mut at, mut count) = (0, self.list().count());
        let near = bias * bias;
        while at < count && count >= 3 {
            let list = self.list();
            let [before, own, after] =
                [list.previous_index(at), at, list.next_index(at)].map(|index| &list.points()[index]);
            let is_near = (&**before - &**own).magnitude_squared() <= near;
            if is_near || TriangulationUtil::orient2d(before, own, after) == Orientation::Collinear {
                self.remove_at(at);
                count -= 1;
            } else {
                at += 1;
            }
        }
    }
}

impl PointList for Point2DList {
    fn list(&self) -> &Point2DList {
        self
    }

    fn list_mut(&mut self) -> &mut Point2DList {
        self
    }
}

macro_rules! is_a_point_list {
    ($class:ty) => {
        impl std::ops::Deref for $class {
            type Target = $crate::Point2DList;
            fn deref(&self) -> &Self::Target {
                &self.list
            }
        }

        impl std::ops::DerefMut for $class {
            fn deref_mut(&mut self) -> &mut Self::Target {
                &mut self.list
            }
        }
    };
}
pub(super) use is_a_point_list;

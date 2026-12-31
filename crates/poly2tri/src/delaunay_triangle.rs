use std::cell::{Cell, RefCell};
use std::fmt;
use std::rc::{Rc, Weak};

use super::exception::{Exception, Result, says};
use super::fixed_array3::Same;
use super::{DTSweepConstraint, FixedArray3, FixedBitArray3, PointRef, TriangulationPoint};

pub type TriangleRef = Rc<DelaunayTriangle>;

/// The context and what it triangulates own the triangles, so these only point at their neighbours.
#[derive(Clone, Debug)]
struct Neighbor(Weak<DelaunayTriangle>);

impl Same for Neighbor {
    fn is_the_same(&self, other: &Self) -> bool {
        self.0.ptr_eq(&other.0)
    }
}

impl Same for PointRef {
    fn is_the_same(&self, other: &Self) -> bool {
        self.equals_object(other)
    }
}

#[derive(Debug, Default)]
pub struct DelaunayTriangle {
    points: RefCell<FixedArray3<PointRef>>,
    neighbors: RefCell<FixedArray3<Neighbor>>,
    edge_is_constrained: Cell<FixedBitArray3>,
    edge_is_delaunay: Cell<FixedBitArray3>,
    is_interior: Cell<bool>,
}

impl DelaunayTriangle {
    pub fn new(p1: PointRef, p2: PointRef, p3: PointRef) -> TriangleRef {
        let own = Self::default();
        {
            let mut points = own.points.borrow_mut();
            for (index, point) in [p1, p2, p3].into_iter().enumerate() {
                points.set_item(index, Some(point)).expect("a triangle has three points");
            }
        }
        Rc::new(own)
    }

    pub fn point(&self, index: usize) -> Result<PointRef> {
        self.points.borrow().item(index)?.ok_or(Exception::NullReference)
    }

    fn point_or_none(&self, index: usize) -> Option<PointRef> {
        self.points.borrow().item(index % 3).ok().flatten()
    }

    fn set_point(&self, index: usize, point: Option<PointRef>) -> Result<()> {
        self.points.borrow_mut().set_item(index, point)
    }

    pub fn neighbor(&self, index: usize) -> Result<Option<TriangleRef>> {
        Ok(self.neighbors.borrow().item(index)?.and_then(|own| own.0.upgrade()))
    }

    fn set_neighbor(&self, index: usize, triangle: Option<&TriangleRef>) -> Result<()> {
        self.neighbors.borrow_mut().set_item(index, triangle.map(|own| Neighbor(Rc::downgrade(own))))
    }

    pub fn edge_is_constrained(&self) -> FixedBitArray3 {
        self.edge_is_constrained.get()
    }

    pub fn edge_is_delaunay(&self) -> FixedBitArray3 {
        self.edge_is_delaunay.get()
    }

    pub fn set_edge_is_delaunay(&self, index: usize, value: bool) -> Result<()> {
        let mut edges = self.edge_is_delaunay.get();
        edges.set_item(index, value)?;
        self.edge_is_delaunay.set(edges);
        Ok(())
    }

    pub fn clear_edge_is_delaunay(&self) {
        self.edge_is_delaunay.set(FixedBitArray3::default());
    }

    pub fn is_interior(&self) -> bool {
        self.is_interior.get()
    }

    pub fn set_is_interior(&self, value: bool) {
        self.is_interior.set(value);
    }

    pub fn index_of(&self, p: &PointRef) -> Result<usize> {
        let found = self.points.borrow().index_of(p);
        found.map_or_else(|| says("Calling index with a point that doesn't exist in triangle"), Ok)
    }

    pub fn index_cw_from(&self, p: &PointRef) -> Result<usize> {
        Ok((self.index_of(p)? + 2) % 3)
    }

    pub fn index_ccw_from(&self, p: &PointRef) -> Result<usize> {
        Ok((self.index_of(p)? + 1) % 3)
    }

    pub fn contains(&self, p: &PointRef) -> bool {
        self.points.borrow().contains(p)
    }

    fn mark_neighbor_at(&self, p1: &PointRef, p2: &PointRef, t: &TriangleRef) -> Result<()> {
        match self.edge_index(p1, p2) {
            Some(index) => self.set_neighbor(index, Some(t)),
            None => says("Error marking neighbors -- t doesn't contain edge p1-p2!"),
        }
    }

    pub fn mark_neighbor(self: &Rc<Self>, t: &TriangleRef) -> Result<()> {
        let shares = [0, 1, 2].map(|index| self.point_or_none(index).filter(|point| t.contains(point)));
        let (across, one, other) = match &shares {
            [_, Some(one), Some(other)] => (0, one, other),
            [Some(one), _, Some(other)] => (1, one, other),
            [Some(one), Some(other), _] => (2, one, other),
            _ => return says("Failed to mark neighbor, doesn't share an edge!"),
        };
        self.set_neighbor(across, Some(t))?;
        t.mark_neighbor_at(one, other, self)
    }

    pub fn clear_neighbors(&self) {
        self.neighbors.borrow_mut().clear();
    }

    pub fn clear_neighbor(&self, triangle: &TriangleRef) -> Result<()> {
        let neighbor = Neighbor(Rc::downgrade(triangle));
        let found = self.neighbors.borrow().index_of(&neighbor);
        found.map_or(Ok(()), |index| self.set_neighbor(index, None))
    }

    pub fn clear(self: &Rc<Self>) -> Result<()> {
        for index in 0..3 {
            if let Some(neighbor) = self.neighbor(index)? {
                neighbor.clear_neighbor(self)?;
            }
        }
        self.clear_neighbors();
        self.points.borrow_mut().clear();
        Ok(())
    }

    pub fn opposite_point(&self, t: &Self, p: &PointRef) -> Result<PointRef> {
        self.point_cw_from(&t.point_cw_from(p)?)
    }

    /// Only here the original goes on with the -1 of a point that is not in the triangle.
    fn index_or_before_the_first(&self, point: &PointRef) -> i32 {
        self.points.borrow().index_of(point).map_or(-1, |index| index as i32)
    }

    pub fn neighbor_cw_from(&self, point: &PointRef) -> Result<Option<TriangleRef>> {
        self.neighbor(((self.index_or_before_the_first(point) + 1) % 3) as usize)
    }

    pub fn neighbor_ccw_from(&self, point: &PointRef) -> Result<Option<TriangleRef>> {
        self.neighbor(((self.index_or_before_the_first(point) + 2) % 3) as usize)
    }

    pub fn neighbor_across_from(&self, point: &PointRef) -> Result<Option<TriangleRef>> {
        let index = usize::try_from(self.index_or_before_the_first(point)).map_err(|_| Exception::IndexOutOfRange)?;
        self.neighbor(index)
    }

    pub fn point_ccw_from(&self, point: &PointRef) -> Result<PointRef> {
        self.point(self.index_ccw_from(point)?)
    }

    pub fn point_cw_from(&self, point: &PointRef) -> Result<PointRef> {
        self.point(self.index_cw_from(point)?)
    }

    fn rotate_cw(&self) -> Result<()> {
        let [first, second, third] = [0, 1, 2].map(|index| self.point_or_none(index));
        self.set_point(2, second)?;
        self.set_point(1, first)?;
        self.set_point(0, third)
    }

    pub fn legalize(&self, o_point: &PointRef, n_point: PointRef) -> Result<()> {
        self.rotate_cw()?;
        self.set_point(self.index_ccw_from(o_point)?, Some(n_point))
    }

    pub fn mark_neighbor_edges(&self) -> Result<()> {
        for index in 0..3 {
            if let Some(neighbor) = self.neighbor(index)? {
                self.mark_edge_at(index, &neighbor)?;
            }
        }
        Ok(())
    }

    fn mark_edge_at(&self, index: usize, triangle: &Self) -> Result<()> {
        let ends = self.point_or_none(index + 1).zip(self.point_or_none(index + 2));
        match ends.filter(|_| self.edge_is_constrained().item(index).unwrap_or_default()) {
            Some((p, q)) => triangle.mark_constrained_edge(&p, &q),
            None => Ok(()),
        }
    }

    pub fn mark_edge(&self, triangle: &Self) -> Result<()> {
        (0..3).try_for_each(|index| self.mark_edge_at(index, triangle))
    }

    pub fn mark_edges_of(&self, triangles: &[TriangleRef]) -> Result<()> {
        triangles.iter().try_for_each(|triangle| triangle.mark_edge(self))
    }

    pub fn mark_constrained_edge_at(&self, index: usize) -> Result<()> {
        self.set_constrained_edge(index, true)
    }

    pub fn mark_constrained_edge_of(&self, edge: &DTSweepConstraint) -> Result<()> {
        self.mark_constrained_edge(&edge.p(), &edge.q())
    }

    pub fn mark_constrained_edge(&self, p: &PointRef, q: &PointRef) -> Result<()> {
        self.edge_index(p, q).map_or(Ok(()), |index| self.set_constrained_edge(index, true))
    }

    pub fn area(&self) -> Result<f64> {
        let [first, second, third] = [self.point(0)?, self.point(1)?, self.point(2)?];
        let (base, height) = (first.x() - second.x(), third.y() - second.y());
        Ok((base * height * 0.5).abs())
    }

    pub fn centroid(&self) -> Result<PointRef> {
        let [first, second, third] = [self.point(0)?, self.point(1)?, self.point(2)?];
        let x = (first.x() + second.x() + third.x()) / 3.0;
        let y = (first.y() + second.y() + third.y()) / 3.0;
        Ok(TriangulationPoint::at(x, y))
    }

    pub fn edge_index(&self, p1: &PointRef, p2: &PointRef) -> Option<usize> {
        let points = self.points.borrow();
        let ends = [points.index_of(p1), points.index_of(p2)];
        let has = |index: usize| ends.contains(&Some(index));
        match [has(0), has(1), has(2)] {
            [_, true, true] => Some(0),
            [true, _, true] => Some(1),
            [true, true, _] => Some(2),
            _ => None,
        }
    }

    pub fn get_constrained_edge_ccw(&self, p: &PointRef) -> Result<bool> {
        self.edge_is_constrained().item(self.index_cw_from(p)?)
    }

    pub fn get_constrained_edge_cw(&self, p: &PointRef) -> Result<bool> {
        self.edge_is_constrained().item(self.index_ccw_from(p)?)
    }

    pub fn get_constrained_edge_across(&self, p: &PointRef) -> Result<bool> {
        self.edge_is_constrained().item(self.index_of(p)?)
    }

    fn set_constrained_edge(&self, index: usize, ce: bool) -> Result<()> {
        let mut edges = self.edge_is_constrained.get();
        edges.set_item(index, ce)?;
        self.edge_is_constrained.set(edges);
        Ok(())
    }

    pub fn set_constrained_edge_ccw(&self, p: &PointRef, ce: bool) -> Result<()> {
        self.set_constrained_edge(self.index_cw_from(p)?, ce)
    }

    pub fn set_constrained_edge_cw(&self, p: &PointRef, ce: bool) -> Result<()> {
        self.set_constrained_edge(self.index_ccw_from(p)?, ce)
    }

    pub fn set_constrained_edge_across(&self, p: &PointRef, ce: bool) -> Result<()> {
        self.set_constrained_edge(self.index_of(p)?, ce)
    }

    pub fn get_delaunay_edge_ccw(&self, p: &PointRef) -> Result<bool> {
        self.edge_is_delaunay().item(self.index_cw_from(p)?)
    }

    pub fn get_delaunay_edge_cw(&self, p: &PointRef) -> Result<bool> {
        self.edge_is_delaunay().item(self.index_ccw_from(p)?)
    }

    pub fn get_delaunay_edge_across(&self, p: &PointRef) -> Result<bool> {
        self.edge_is_delaunay().item(self.index_of(p)?)
    }

    pub fn set_delaunay_edge_ccw(&self, p: &PointRef, ce: bool) -> Result<()> {
        self.set_edge_is_delaunay(self.index_cw_from(p)?, ce)
    }

    pub fn set_delaunay_edge_cw(&self, p: &PointRef, ce: bool) -> Result<()> {
        self.set_edge_is_delaunay(self.index_ccw_from(p)?, ce)
    }

    pub fn set_delaunay_edge_across(&self, p: &PointRef, ce: bool) -> Result<()> {
        self.set_edge_is_delaunay(self.index_of(p)?, ce)
    }

    pub fn get_edge(&self, index: usize) -> Result<Option<Rc<DTSweepConstraint>>> {
        if index > 2 {
            return Ok(None);
        }
        let [one, other] = [self.point((index + 1) % 3)?, self.point((index + 2) % 3)?];
        Ok(one.get_edge(Some(&other)).or_else(|| other.get_edge(Some(&one))))
    }

    pub fn get_edge_ccw(&self, p: &PointRef) -> Result<Option<Rc<DTSweepConstraint>>> {
        self.get_edge(self.index_cw_from(p)?)
    }

    pub fn get_edge_cw(&self, p: &PointRef) -> Result<Option<Rc<DTSweepConstraint>>> {
        self.get_edge(self.index_ccw_from(p)?)
    }

    pub fn get_edge_across(&self, p: &PointRef) -> Result<Option<Rc<DTSweepConstraint>>> {
        self.get_edge(self.index_of(p)?)
    }
}

impl fmt::Display for DelaunayTriangle {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for (index, point) in self.points.borrow().enumerate().enumerate() {
            let between = if index > 0 { "," } else { "" };
            write!(f, "{between}{}", point.map(|point| point.to_string()).unwrap_or_default())?;
        }
        Ok(())
    }
}

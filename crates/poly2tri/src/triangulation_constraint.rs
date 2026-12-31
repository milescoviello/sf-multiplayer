use std::cell::{Cell, RefCell};
use std::fmt;
use std::rc::{Rc, Weak};

use super::exception::{Exception, Result};
use super::math_util::MathUtil;
use super::{Point2D, PointRef};

#[derive(Debug)]
enum End {
    Held(PointRef),
    HoldsUs(Weak<Point2D>),
}

impl End {
    fn point(&self) -> PointRef {
        match self {
            Self::Held(point) => point.clone(),
            Self::HoldsUs(point) => point.upgrade().expect("a constraint lives in the list of its upper point"),
        }
    }
}

#[derive(Debug)]
pub struct TriangulationConstraint {
    p: RefCell<PointRef>,
    q: RefCell<End>,
    constraint_code: Cell<u32>,
}

/// The original has a class of its own for a constraint that its upper point keeps.
pub type DTSweepConstraint = TriangulationConstraint;

fn in_order<'a>(p1: &'a PointRef, p2: &'a PointRef) -> [&'a PointRef; 2] {
    if p1.y() > p2.y() || p1.y() >= p2.y() && p1.x() > p2.x() { [p2, p1] } else { [p1, p2] }
}

impl TriangulationConstraint {
    pub fn new(p1: &PointRef, p2: &PointRef) -> Result<Self> {
        let [p, q] = in_order(p1, p2);
        Self::between(p, End::Held(q.clone()))
    }

    /// `DTSweepConstraint`
    pub fn new_for_the_sweep(p1: &PointRef, p2: &PointRef) -> Result<Rc<Self>> {
        let [p, q] = in_order(p1, p2);
        let own = Rc::new(Self::between(p, End::HoldsUs(Rc::downgrade(q)))?);
        q.as_triangulation_point()?.add_edge(own.clone());
        Ok(own)
    }

    fn between(p: &PointRef, q: End) -> Result<Self> {
        let own = Self { p: RefCell::new(p.clone()), q: RefCell::new(q), constraint_code: Cell::new(0) };
        own.calculate_constraint_code()?;
        Ok(own)
    }

    pub fn p(&self) -> PointRef {
        self.p.borrow().clone()
    }

    pub fn q(&self) -> PointRef {
        self.q.borrow().point()
    }

    pub fn set_p(&self, value: Option<&PointRef>) -> Result<()> {
        let Some(value) = value.filter(|value| !Rc::ptr_eq(value, &self.p())) else { return Ok(()) };
        self.p.replace(value.clone());
        self.calculate_constraint_code()
    }

    pub fn set_q(&self, value: Option<&PointRef>) -> Result<()> {
        let Some(value) = value.filter(|value| !Rc::ptr_eq(value, &self.q())) else { return Ok(()) };
        let end = match &*self.q.borrow() {
            End::Held(_) => End::Held(value.clone()),
            End::HoldsUs(_) => End::HoldsUs(Rc::downgrade(value)),
        };
        self.q.replace(end);
        self.calculate_constraint_code()
    }

    pub fn constraint_code(&self) -> u32 {
        self.constraint_code.get()
    }

    pub fn calculate_constraint_code(&self) -> Result<()> {
        self.constraint_code.set(Self::constraint_code_of(Some(&self.p()), Some(&self.q()))?);
        Ok(())
    }

    /// The original looks twice at the first point and never at the second.
    pub fn constraint_code_of(p: Option<&PointRef>, q: Option<&PointRef>) -> Result<u32> {
        let p = p.ok_or(Exception::ArgumentNull)?;
        let q = q.ok_or(Exception::NullReference)?;
        let code = |point: &PointRef| point.as_triangulation_point().map(|own| own.vertex_code().to_le_bytes());
        Ok(MathUtil::jenkins32_hash(&code(q)?, MathUtil::jenkins32_hash(&code(p)?, 0)))
    }
}

impl fmt::Display for TriangulationConstraint {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "[P={}, Q={} : {{{}}}]", self.p(), self.q(), self.constraint_code())
    }
}

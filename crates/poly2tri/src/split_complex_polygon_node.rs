use std::cell::RefCell;
use std::fmt;
use std::rc::Rc;

use sf_runtime::identity_hash;

use super::exception::{Exception, Result, says};
use super::math_util::EPSILON;
use super::{Point2D, PointRef};

pub type NodeRef = Rc<SplitComplexPolygonNode>;

/// Two of them are equal when their points are, so connections are found and removed by place and not by node.
#[derive(Debug, Default)]
pub struct SplitComplexPolygonNode {
    connected: RefCell<Vec<NodeRef>>,
    position: RefCell<Option<PointRef>>,
}

impl PartialEq for SplitComplexPolygonNode {
    fn eq(&self, other: &Self) -> bool {
        matches!((self.position(), other.position()), (Ok(own), Ok(other)) if own.equals(&other))
    }
}

fn is_righter(sin_a: f64, cos_a: f64, sin_b: f64, cos_b: f64) -> bool {
    if sin_a < 0.0 { sin_b > 0.0 || cos_a <= cos_b } else { !(sin_b < 0.0 || cos_a <= cos_b) }
}

impl SplitComplexPolygonNode {
    pub fn get_hash_code(&self) -> i32 {
        identity_hash(self)
    }

    pub fn new(position: PointRef) -> NodeRef {
        Rc::new(Self { connected: RefCell::default(), position: RefCell::new(Some(position)) })
    }

    pub fn num_connected(&self) -> usize {
        self.connected.borrow().len()
    }

    pub fn position(&self) -> Result<PointRef> {
        self.position.borrow().clone().ok_or(Exception::NullReference)
    }

    pub fn set_position(&self, value: Option<PointRef>) {
        self.position.replace(value);
    }

    pub fn item(&self, index: usize) -> Result<NodeRef> {
        self.connected.borrow().get(index).cloned().ok_or(Exception::ArgumentOutOfRange)
    }

    pub fn is_connected_to(&self, me: &Self) -> bool {
        self.connected.borrow().iter().any(|node| **node == *me)
    }

    pub fn add_connection(&self, to_me: &NodeRef) {
        if !self.is_connected_to(to_me) && **to_me != *self {
            self.connected.borrow_mut().push(to_me.clone());
        }
    }

    pub fn remove_connection(&self, from_me: &Self) {
        let found = self.connected.borrow().iter().position(|node| **node == *from_me);
        self.remove_connection_by_index(found.unwrap_or(usize::MAX));
    }

    pub fn remove_connection_by_index(&self, index: usize) {
        if index < self.num_connected() {
            self.connected.borrow_mut().remove(index);
        }
    }

    pub fn clear_connections(&self) {
        self.connected.borrow_mut().clear();
    }

    pub fn get_rightest_connection(&self, incoming: &NodeRef) -> Result<Option<NodeRef>> {
        match self.num_connected() {
            0 => return says("the connection graph is inconsistent"),
            1 => return Ok(Some(incoming.clone())),
            _ => {}
        }
        let position = self.position()?;
        let towards = &*position - &*incoming.position()?;
        let length = towards.magnitude();
        towards.normalize();
        if length <= EPSILON {
            return says("Length too small");
        }
        let angle = |direction: &Point2D| (towards.cross(direction), towards.dot(direction));
        let mut rightest: Option<NodeRef> = None;
        for node in self.connected.borrow().iter().filter(|node| **node != *incoming) {
            let direction = &*node.position()? - &*position;
            let length = direction.magnitude_squared();
            direction.normalize();
            if length <= EPSILON * EPSILON {
                return says("Length too small");
            }
            let is_better = match &rightest {
                None => true,
                Some(best) => {
                    let best = &*best.position()? - &*position;
                    best.normalize();
                    let ((sin_a, cos_a), (sin_b, cos_b)) = (angle(&direction), angle(&best));
                    is_righter(sin_a, cos_a, sin_b, cos_b)
                }
            };
            if is_better {
                rightest = Some(node.clone());
            }
        }
        Ok(rightest)
    }

    pub fn get_rightest_connection_from(&self, incoming_direction: &Point2D) -> Result<Option<NodeRef>> {
        let position = &*self.position()? - incoming_direction;
        self.get_rightest_connection(&Self::new(Rc::new(position)))
    }
}

pub fn remainder(x: i32, modulus: i32) -> i32 {
    let mut value = x % modulus;
    while value < 0 {
        value += modulus;
    }
    value
}

impl fmt::Display for SplitComplexPolygonNode {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let position = |node: &Self| node.position().map(|point| point.to_string()).unwrap_or_default();
        let connected: Vec<String> = self.connected.borrow().iter().map(|node| position(node)).collect();
        write!(f, "{} -> {}", position(self), connected.join(", "))
    }
}

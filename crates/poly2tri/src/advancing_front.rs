use std::cell::{Cell, RefCell};
use std::fmt;
use std::rc::{Rc, Weak};

use sf_runtime::double_to_string;

use super::exception::{Exception, Result, says};
use super::{PointRef, TriangleRef};

pub type NodeRef = Rc<AdvancingFrontNode>;

#[derive(Debug)]
pub struct AdvancingFrontNode {
    next: RefCell<Weak<Self>>,
    prev: RefCell<Weak<Self>>,
    pub value: Cell<f64>,
    pub point: PointRef,
    triangle: RefCell<Option<TriangleRef>>,
}

fn weak(node: Option<&NodeRef>) -> Weak<AdvancingFrontNode> {
    node.map(Rc::downgrade).unwrap_or_default()
}

impl AdvancingFrontNode {
    pub fn new(point: PointRef) -> NodeRef {
        let value = Cell::new(point.x());
        Rc::new(Self { next: RefCell::default(), prev: RefCell::default(), value, point, triangle: RefCell::default() })
    }

    pub fn has_next(&self) -> bool {
        self.next.borrow().strong_count() > 0
    }

    pub fn has_prev(&self) -> bool {
        self.prev.borrow().strong_count() > 0
    }

    pub fn next(&self) -> Result<NodeRef> {
        self.next.borrow().upgrade().ok_or(Exception::NullReference)
    }

    pub fn set_next(&self, node: Option<&NodeRef>) {
        self.next.replace(weak(node));
    }

    pub fn prev(&self) -> Result<NodeRef> {
        self.prev.borrow().upgrade().ok_or(Exception::NullReference)
    }

    pub fn set_prev(&self, node: Option<&NodeRef>) {
        self.prev.replace(weak(node));
    }

    pub fn triangle(&self) -> Result<TriangleRef> {
        self.triangle.borrow().clone().ok_or(Exception::NullReference)
    }

    pub fn set_triangle(&self, triangle: Option<&TriangleRef>) {
        self.triangle.replace(triangle.cloned());
    }
}

#[derive(Debug)]
pub struct AdvancingFront {
    pub head: NodeRef,
    pub tail: NodeRef,
    search: Option<NodeRef>,
    nodes: Vec<NodeRef>,
}

impl AdvancingFront {
    pub fn new(head: NodeRef, tail: NodeRef) -> Self {
        let nodes = vec![head.clone(), tail.clone()];
        Self { search: Some(head.clone()), head, tail, nodes }
    }

    pub fn add_node(&mut self, node: &NodeRef) {
        self.nodes.push(node.clone());
    }

    /// The sweep goes on from nodes that are no longer part of the front, so `nodes` keeps them, and nothing is done here.
    pub fn remove_node(&mut self, _: &NodeRef) {}

    fn find_search_node(&self) -> Result<NodeRef> {
        self.search.clone().ok_or(Exception::NullReference)
    }

    pub fn locate_node(&mut self, x: f64) -> Result<Option<NodeRef>> {
        let mut node = self.find_search_node()?;
        if x < node.value.get() {
            while let Ok(before) = node.prev() {
                node = before;
                if x >= node.value.get() {
                    self.search = Some(node.clone());
                    return Ok(Some(node));
                }
            }
        } else {
            while let Ok(after) = node.next() {
                node = after;
                if x < node.value.get() {
                    self.search = node.prev().ok();
                    return Ok(self.search.clone());
                }
            }
        }
        Ok(None)
    }

    pub fn locate_point(&mut self, point: &PointRef) -> Result<Option<NodeRef>> {
        let node = self.find_search_node()?;
        let (x, node_x) = (point.x(), node.point.x());
        let is_at = |node: &NodeRef| Rc::ptr_eq(point, &node.point);
        let found = if x.partial_cmp(&node_x) == Some(std::cmp::Ordering::Equal) {
            if is_at(&node) {
                Some(node)
            } else if is_at(&node.prev()?) {
                node.prev().ok()
            } else if is_at(&node.next()?) {
                node.next().ok()
            } else {
                return says("Failed to find Node for given afront point");
            }
        } else {
            let beside: fn(&AdvancingFrontNode) -> Result<NodeRef> =
                if x < node_x { AdvancingFrontNode::prev } else { AdvancingFrontNode::next };
            std::iter::successors(beside(&node).ok(), |node| beside(node).ok()).find(is_at)
        };
        self.search = found;
        Ok(self.search.clone())
    }
}

impl fmt::Display for AdvancingFront {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        let mut node = self.head.clone();
        while !Rc::ptr_eq(&node, &self.tail) {
            write!(f, "{}->", double_to_string(node.point.x()))?;
            node = node.next().map_err(|_| fmt::Error)?;
        }
        f.write_str(&double_to_string(self.tail.point.x()))
    }
}

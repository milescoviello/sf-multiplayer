use std::cell::RefCell;
use std::rc::Rc;

use crate::{Touch, TouchPhase};

pub type TouchReference = Rc<RefCell<Touch>>;

#[derive(Debug)]
pub struct TouchPool {
    used_touches: Vec<TouchReference>,
    free_touches: Vec<TouchReference>,
}

impl Default for TouchPool {
    fn default() -> Self {
        Self::with_capacity(16)
    }
}

impl TouchPool {
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            used_touches: Vec::with_capacity(capacity),
            free_touches: (0..capacity).map(|_| TouchReference::default()).collect(),
        }
    }

    pub fn touches(&self) -> &[TouchReference] {
        &self.used_touches
    }

    pub fn find_or_create_touch(&mut self, finger_id: i32) -> TouchReference {
        self.find_touch(finger_id).unwrap_or_else(|| {
            let touch = self.new_touch();
            touch.borrow_mut().finger_id = finger_id;
            self.used_touches.push(Rc::clone(&touch));
            touch
        })
    }

    pub fn find_touch(&self, finger_id: i32) -> Option<TouchReference> {
        self.used_touches.iter().find(|touch| touch.borrow().finger_id == finger_id).cloned()
    }

    fn new_touch(&mut self) -> TouchReference {
        self.free_touches.pop().unwrap_or_default()
    }

    pub fn free_touch(&mut self, touch: TouchReference) {
        touch.borrow_mut().reset();
        self.free_touches.push(touch);
    }

    pub fn free_ended_touches(&mut self) {
        self.used_touches.retain(|touch| touch.borrow().phase != TouchPhase::Ended);
    }
}

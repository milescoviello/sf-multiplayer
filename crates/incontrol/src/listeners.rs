use std::fmt;
use std::rc::Rc;

use crate::BindingSourceType;

pub type Listener = Rc<dyn Fn(BindingSourceType)>;

#[derive(Clone, Default)]
pub struct Listeners(Vec<Listener>);

impl fmt::Debug for Listeners {
    fn fmt(&self, out: &mut fmt::Formatter) -> fmt::Result {
        write!(out, "{} listeners", self.0.len())
    }
}

impl Listeners {
    pub fn add(&mut self, listener: Listener) {
        self.0.push(listener);
    }

    pub fn remove(&mut self, listener: &Listener) {
        if let Some(place) = self.0.iter().rposition(|own| Rc::ptr_eq(own, listener)) {
            self.0.remove(place);
        }
    }

    pub(crate) fn tell(&self, input_type: BindingSourceType) {
        self.0.iter().for_each(|listener| listener(input_type));
    }
}

use super::exception::{Exception, Result};

pub trait Same {
    fn is_the_same(&self, other: &Self) -> bool;
}

#[derive(Clone, Debug)]
pub struct FixedArray3<T>([Option<T>; 3]);

impl<T> Default for FixedArray3<T> {
    fn default() -> Self {
        Self([None, None, None])
    }
}

impl<T: Same + Clone> FixedArray3<T> {
    pub fn item(&self, index: usize) -> Result<Option<T>> {
        self.0.get(index).cloned().ok_or(Exception::IndexOutOfRange)
    }

    pub fn set_item(&mut self, index: usize, value: Option<T>) -> Result<()> {
        *self.0.get_mut(index).ok_or(Exception::IndexOutOfRange)? = value;
        Ok(())
    }

    pub fn contains(&self, value: &T) -> bool {
        self.index_of(value).is_some()
    }

    pub fn index_of(&self, value: &T) -> Option<usize> {
        self.0.iter().position(|own| own.as_ref().is_some_and(|own| own.is_the_same(value)))
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn clear_value(&mut self, value: &T) {
        for own in &mut self.0 {
            own.take_if(|own| own.is_the_same(value));
        }
    }

    pub fn enumerate(&self) -> impl Iterator<Item = Option<T>> {
        self.0.iter().cloned()
    }

    pub fn get_enumerator(&self) -> impl Iterator<Item = Option<T>> {
        self.enumerate()
    }
}

use super::exception::{Exception, Result};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FixedBitArray3([bool; 3]);

impl FixedBitArray3 {
    pub fn item(&self, index: usize) -> Result<bool> {
        self.0.get(index).copied().ok_or(Exception::IndexOutOfRange)
    }

    pub fn set_item(&mut self, index: usize, value: bool) -> Result<()> {
        *self.0.get_mut(index).ok_or(Exception::IndexOutOfRange)? = value;
        Ok(())
    }

    pub fn contains(&self, value: bool) -> bool {
        self.0.contains(&value)
    }

    pub fn index_of(&self, value: bool) -> Option<usize> {
        self.0.iter().position(|own| *own == value)
    }

    pub fn clear(&mut self) {
        self.0 = [false; 3];
    }

    pub fn clear_value(&mut self, value: bool) {
        for own in self.0.iter_mut().filter(|own| **own == value) {
            *own = false;
        }
    }

    pub fn enumerate(&self) -> impl Iterator<Item = bool> {
        self.0.into_iter()
    }

    pub fn get_enumerator(&self) -> impl Iterator<Item = bool> {
        self.enumerate()
    }
}

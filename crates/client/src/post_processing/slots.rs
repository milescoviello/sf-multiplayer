#[derive(Clone, Debug)]
pub struct Slots<T> {
    slots: Vec<Option<T>>,
    free: Vec<usize>,
}

impl<T> Default for Slots<T> {
    fn default() -> Self {
        Self { slots: vec![], free: vec![] }
    }
}

impl<T> Slots<T> {
    /// The game's runtime fills the place that was left last, and reads in the order of the places.
    pub fn insert(&mut self, value: T) {
        match self.free.pop() {
            Some(place) => self.slots[place] = Some(value),
            None => self.slots.push(Some(value)),
        }
    }

    pub fn find(&self, is_sought: impl Fn(&T) -> bool) -> Option<&T> {
        self.slots.iter().flatten().find(|own| is_sought(own))
    }

    pub fn remove(&mut self, is_sought: impl Fn(&T) -> bool) -> Option<T> {
        let place = self.slots.iter().position(|own| own.as_ref().is_some_and(&is_sought))?;
        self.free.push(place);
        self.slots[place].take()
    }

    pub fn take_all(&mut self) -> impl Iterator<Item = T> {
        std::mem::take(self).slots.into_iter().flatten()
    }
}

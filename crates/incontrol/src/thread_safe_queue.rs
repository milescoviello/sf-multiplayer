use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard, PoisonError};

#[derive(Debug, Default)]
pub struct ThreadSafeQueue<T> {
    data: Mutex<VecDeque<T>>,
}

impl<T> ThreadSafeQueue<T> {
    pub fn with_capacity(capacity: usize) -> Self {
        Self { data: Mutex::new(VecDeque::with_capacity(capacity)) }
    }

    fn locked(&self) -> MutexGuard<'_, VecDeque<T>> {
        self.data.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn enqueue(&self, item: T) {
        self.locked().push_back(item);
    }

    pub fn dequeue(&self) -> Option<T> {
        self.locked().pop_front()
    }

    pub fn dequeue_into(&self, list: &mut Vec<T>) -> usize {
        let mut data = self.locked();
        let count = data.len();
        list.extend(data.drain(..));
        count
    }
}

impl<T: Default> ThreadSafeQueue<T> {
    pub fn dequeue_or_default(&self) -> T {
        self.dequeue().unwrap_or_default()
    }
}

#[derive(Clone, Debug)]
pub(crate) struct RingBuffer<T> {
    data: Vec<T>,
    head: usize,
    tail: usize,
}

impl<T: Copy + Default> RingBuffer<T> {
    pub(crate) fn new(size: usize) -> Self {
        assert!(size > 0, "RingBuffer size must be 1 or greater.");
        Self { data: vec![T::default(); size + 1], head: 0, tail: 0 }
    }

    pub(crate) fn enqueue(&mut self, value: T) {
        let size = self.data.len();
        self.head = (self.head + 1) % size;
        if self.head == self.tail {
            self.tail = (self.tail + 1) % size;
        }
        self.data[self.head] = value;
    }

    pub(crate) fn dequeue(&mut self) -> T {
        if self.tail != self.head {
            self.tail = (self.tail + 1) % self.data.len();
        }
        self.data[self.tail]
    }
}

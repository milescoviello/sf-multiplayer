use sf_runtime::single_with_decimals;

pub fn merge<T>(dir: Vec<T>, merge_with: Vec<T>) -> Vec<T> {
    dir.into_iter().chain(merge_with).collect()
}

pub fn fetch_component<T: Default>(components: &mut Vec<T>) -> &mut T {
    if components.is_empty() {
        components.push(T::default());
    }
    &mut components[0]
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ByteFloat {
    pub value: i8,
}

impl ByteFloat {
    pub fn new(value: f32) -> Self {
        const FRACTOR: f64 = 10.0;
        const DECIMALS: u32 = 1;
        let rounded: f32 = single_with_decimals(value, DECIMALS).parse().expect("a number that was just written");
        Self { value: (f64::from(rounded.clamp(-128.0, 127.0)) * FRACTOR) as i32 as i8 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RectTransform {
    pub anchored_position: [f32; 2],
    pub size_delta: [f32; 2],
    pub pivot: [f32; 2],
}

fn each(make: impl Fn(usize) -> f32) -> [f32; 2] {
    [make(0), make(1)]
}

impl RectTransform {
    fn rest_of_the_pivot(&self) -> [f32; 2] {
        self.pivot.map(|share| 1.0 - share)
    }

    fn offset_min(&self) -> [f32; 2] {
        let before = each(|axis| self.size_delta[axis] * self.pivot[axis]);
        each(|axis| self.anchored_position[axis] - before[axis])
    }

    fn offset_max(&self) -> [f32; 2] {
        let rest = self.rest_of_the_pivot();
        let behind = each(|axis| self.size_delta[axis] * rest[axis]);
        each(|axis| self.anchored_position[axis] + behind[axis])
    }

    fn set_offset_min(&mut self, to: [f32; 2]) {
        let (from, rest) = (self.offset_min(), self.rest_of_the_pivot());
        for axis in 0..2 {
            let by = to[axis] - from[axis];
            self.size_delta[axis] -= by;
            self.anchored_position[axis] += by * rest[axis];
        }
    }

    fn set_offset_max(&mut self, to: [f32; 2]) {
        let from = self.offset_max();
        for axis in 0..2 {
            let by = to[axis] - from[axis];
            self.size_delta[axis] += by;
            self.anchored_position[axis] += by * self.pivot[axis];
        }
    }

    pub fn set_rect_width(&mut self, size: [f32; 2], new_size: [f32; 2]) {
        let by = each(|axis| new_size[axis] - size[axis]);
        let min = self.offset_min();
        let before = each(|axis| (f64::from(by[axis]) * f64::from(self.pivot[axis])) as f32);
        self.set_offset_min(each(|axis| min[axis] - before[axis]));
        let max = self.offset_max();
        let behind = each(|axis| (f64::from(by[axis]) * (1.0 - f64::from(self.pivot[axis]))) as f32);
        self.set_offset_max(each(|axis| max[axis] + behind[axis]));
    }
}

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

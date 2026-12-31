pub fn identity_hash<T: ?Sized>(own: &T) -> i32 {
    const GOLDEN_RATIO: u32 = 2_654_435_761;
    let address = std::ptr::from_ref(own).addr() as u32;
    (address << 3).wrapping_mul(GOLDEN_RATIO) as i32
}

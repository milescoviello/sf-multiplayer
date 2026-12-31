pub fn copy(source: &[u32], destination: &mut [u32], length: usize) {
    destination[..length].copy_from_slice(&source[..length]);
}

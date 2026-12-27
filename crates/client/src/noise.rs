use glam::Vec3;

fn corner(x: i32, y: i32, z: i32) -> f32 {
    let mut mixed = (x as u32).wrapping_mul(0x9e37_79b1) ^ (y as u32).wrapping_mul(0x85eb_ca77);
    mixed ^= (z as u32).wrapping_mul(0xc2b2_ae3d);
    mixed = (mixed ^ (mixed >> 15)).wrapping_mul(0x2c1b_3c6d);
    mixed = (mixed ^ (mixed >> 12)).wrapping_mul(0x297a_2d39);
    (mixed ^ (mixed >> 15)) as f32 / u32::MAX as f32 * 2.0 - 1.0
}

fn value(at: Vec3) -> f32 {
    let base = at.floor();
    let part = at - base;
    let ease = part * part * (Vec3::splat(3.0) - 2.0 * part);
    let [x, y, z] = [base.x as i32, base.y as i32, base.z as i32];
    let mix = |low: f32, high: f32, share: f32| low + (high - low) * share;
    let row = |y: i32, z: i32| mix(corner(x, y, z), corner(x.wrapping_add(1), y, z), ease.x);
    let layer = |z: i32| mix(row(y, z), row(y.wrapping_add(1), z), ease.y);
    mix(layer(z), layer(z.wrapping_add(1)), ease.z)
}

pub fn curl(at: Vec3) -> Vec3 {
    const STEP: f32 = 0.01;
    const APART: Vec3 = Vec3::new(31.4, 47.2, 12.7);
    let slope = |field: f32, axis: Vec3| {
        let at = at + APART * field;
        (value(at + axis * STEP) - value(at - axis * STEP)) / (2.0 * STEP)
    };
    Vec3::new(
        slope(2.0, Vec3::Y) - slope(1.0, Vec3::Z),
        slope(0.0, Vec3::Z) - slope(2.0, Vec3::X),
        slope(1.0, Vec3::X) - slope(0.0, Vec3::Y),
    ) * 0.5
}

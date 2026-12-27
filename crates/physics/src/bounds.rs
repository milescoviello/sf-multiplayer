use crate::capsule::Capsule;
use crate::math::{Mat33, Transform, Vec3, vec3};

const SNAP_BITS: u32 = 4;
const ALWAYS_SET_IN_A_MAXIMUM: u32 = 1 << 2;

/// The game snaps bounds outward, so shapes that miss by a few float steps are still a pair and count for sleep.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Bounds {
    pub low: [u32; 3],
    pub high: [u32; 3],
}

impl Bounds {
    pub fn of_box(place: &Transform, half: Vec3, contact_offset: f32) -> Self {
        let [x, y, z] = Mat33::from_quat(place.rotation).columns;
        let reach = ((x * half.x).map(f32::abs) + (y * half.y).map(f32::abs)) + (z * half.z).map(f32::abs);
        Self::around(place.position, reach, contact_offset)
    }

    pub fn of_sphere(center: Vec3, radius: f32, contact_offset: f32) -> Self {
        Self::around(center, vec3(radius, radius, radius), contact_offset)
    }

    pub fn of_capsule(place: &Transform, capsule: Capsule, contact_offset: f32) -> Self {
        let reach =
            (Mat33::from_quat(place.rotation).columns[0]).map(|part| part.abs() * capsule.half_height + capsule.radius);
        Self::around(place.position, reach, contact_offset)
    }

    fn around(center: Vec3, reach: Vec3, contact_offset: f32) -> Self {
        let low = (center - reach).map(|part| part - contact_offset);
        let high = (center + reach).map(|part| part + contact_offset);
        let snapped = |value: f32| ordered(value) >> SNAP_BITS;
        Self {
            low: [low.x, low.y, low.z].map(|value| (snapped(value) - 1) << SNAP_BITS),
            high: [high.x, high.y, high.z].map(|value| (snapped(value) + 1) << SNAP_BITS | ALWAYS_SET_IN_A_MAXIMUM),
        }
    }
}

fn ordered(value: f32) -> u32 {
    let bits = value.to_bits();
    if value.is_sign_negative() { !bits } else { bits | 1 << 31 }
}

use crate::capsule::Capsule;
use crate::hull::Solid;
use crate::math::{Mat33, Quat, Transform, Vec3, vec3};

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
        Self::around(place.position, reach_of_box(place, half), contact_offset)
    }

    pub fn of_hull(place: &Transform, solid: &Solid, contact_offset: f32) -> Self {
        let (center, reach) = around_hull(place, solid);
        Self::around(center, reach, contact_offset)
    }

    /// The last bit decides ties in the sweep and with them the pair numbers, so the margin goes in first as in the
    /// engine; boxes and hulls get it last.
    pub fn of_sphere(center: Vec3, radius: f32, contact_offset: f32) -> Self {
        let reach = radius + contact_offset;
        Self::around(center, vec3(reach, reach, reach), 0.0)
    }

    pub fn of_capsule(place: &Transform, capsule: Capsule, contact_offset: f32) -> Self {
        let Quat { x, y, z, w } = place.rotation;
        let (x2, w2) = (x * 2.0, w * 2.0);
        let along = vec3((w2 * w - 1.0) + x2 * x, w2 * z + x2 * y, -(w2 * y) + x2 * z);
        let reach = along.map(|part| (part.abs() * capsule.half_height + capsule.radius) + contact_offset);
        Self::around(place.position, reach, 0.0)
    }

    pub fn meets(&self, other: &Self) -> bool {
        (0..3).all(|axis| self.low[axis] <= other.high[axis] && other.low[axis] <= self.high[axis])
    }

    pub(crate) fn and(&self, other: &Self) -> Self {
        Self {
            low: std::array::from_fn(|axis| self.low[axis].min(other.low[axis])),
            high: std::array::from_fn(|axis| self.high[axis].max(other.high[axis])),
        }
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

pub fn reach_of_box(place: &Transform, half: Vec3) -> Vec3 {
    let [x, y, z] = Mat33::from_quat(place.rotation).columns;
    ((x * half.x).map(f32::abs) + (y * half.y).map(f32::abs)) + (z * half.z).map(f32::abs)
}

pub fn reach_of_capsule(place: &Transform, capsule: Capsule) -> Vec3 {
    Mat33::from_quat(place.rotation).columns[0].map(|part| part.abs() * capsule.half_height + capsule.radius)
}

/// Unity asks for the bounds with a margin of nothing and keeps their middle and half: each way there and back rounds.
pub fn middle_and_half(center: Vec3, reach: Vec3) -> (Vec3, Vec3) {
    let halved = |low: Vec3, high: Vec3| ((high + low) * 0.5, (high - low) * 0.5);
    let (center, reach) = halved(center - reach, center + reach);
    halved(center - reach, center + reach)
}

pub fn around_hull(place: &Transform, solid: &Solid) -> (Vec3, Vec3) {
    let turned = Mat33::from_quat(place.rotation).columns;
    let scale = solid.scale.to_array();
    let [x, y, z] = [0, 1, 2].map(|axis| turned[axis] * scale[axis]);
    let (low, high) = (solid.convex.lowest, solid.convex.highest);
    let (middle, half) = ((low + high) * 0.5, (high - low) * 0.5);
    let reach = ((x * half.x).map(f32::abs) + (y * half.y).map(f32::abs)) + (z * half.z).map(f32::abs);
    (place.position + (x * middle.x + y * middle.y + z * middle.z), reach)
}

fn ordered(value: f32) -> u32 {
    let bits = value.to_bits();
    if value.is_sign_negative() { !bits } else { bits | 1 << 31 }
}

#[cfg(test)]
mod tests {
    use super::Bounds;
    use crate::capsule::Capsule;
    use crate::math::{Transform, vec3};

    #[test]
    fn a_round_shape_gets_its_margin_before_it_goes_from_the_middle_outward() {
        const ADDED_AFTERWARD: u32 = 0xc005_c270;
        let (center, radius, margin) = (vec3(2.95, 2.95, 2.95), 0.85, 0.01);
        let ball = Bounds::of_sphere(center, radius, margin).low[1];
        let place = Transform { position: center, ..Transform::IDENTITY };
        let capsule = Bounds::of_capsule(&place, Capsule { radius, half_height: 1.0 }, margin).low[1];
        assert_eq!([ball, capsule], [ADDED_AFTERWARD + 16; 2]);
    }
}

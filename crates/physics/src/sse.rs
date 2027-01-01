use crate::math::{Mat33, Quat, Transform, Vec3, vec3};

#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub rotation: Mat33,
    pub position: Vec3,
}

pub fn dot(a: Vec3, b: Vec3) -> f32 {
    (a.x * b.x + a.y * b.y) + a.z * b.z
}

pub fn dot4(a: Quat, b: Quat) -> f32 {
    (a.x * b.x + a.w * b.w) + (a.y * b.y + a.z * b.z)
}

/// The engine adds the four products in another order in every second lane, and a comparison holds only when it holds in
/// all lanes.
pub fn is_dot4_below(a: Quat, b: Quat, limit: f32) -> bool {
    dot4(a, b) < limit && (a.x * b.x + a.y * b.y) + (a.z * b.z + a.w * b.w) < limit
}

pub fn sum(v: Vec3) -> f32 {
    (v.x + v.y) + v.z
}

pub fn length(v: Vec3) -> f32 {
    dot(v, v).sqrt()
}

pub fn normalized(v: Vec3) -> Vec3 {
    let length = length(v);
    v.map(|part| part / length)
}

pub fn largest(v: Vec3) -> f32 {
    v.x.max(v.y).max(v.z)
}

pub fn smallest(v: Vec3) -> f32 {
    v.x.min(v.y).min(v.z)
}

pub fn min(a: Vec3, b: Vec3) -> Vec3 {
    vec3(a.x.min(b.x), a.y.min(b.y), a.z.min(b.z))
}

pub fn max(a: Vec3, b: Vec3) -> Vec3 {
    vec3(a.x.max(b.x), a.y.max(b.y), a.z.max(b.z))
}

pub fn times(m: &Mat33, v: Vec3) -> Vec3 {
    m.transform(v)
}

pub fn transpose_times(m: &Mat33, v: Vec3) -> Vec3 {
    let [a, b, c] = m.columns.map(|column| column.multiply(v));
    vec3(sum(a), sum(b), sum(c))
}

pub fn transposed(m: &Mat33) -> Mat33 {
    let [a, b, c] = m.columns;
    Mat33 { columns: [vec3(a.x, b.x, c.x), vec3(a.y, b.y, c.y), vec3(a.z, b.z, c.z)] }
}

pub fn rotate(q: Quat, v: Vec3) -> Vec3 {
    turned_half(q, v, q.w) * 2.0
}

fn turned_half(q: Quat, v: Vec3, w: f32) -> Vec3 {
    let u = vec3(q.x, q.y, q.z);
    let kept = v * (q.w * q.w + -0.5);
    let crossed = u.cross(v) * w + kept;
    u * dot(u, v) + crossed
}

pub fn multiply(a: Quat, b: Quat) -> Quat {
    let (u, v) = (vec3(a.x, a.y, a.z), vec3(b.x, b.y, b.z));
    let real = a.w * b.w - dot(u, v);
    let imaginary = (u * b.w + v * a.w) + u.cross(v);
    Quat { x: imaginary.x, y: imaginary.y, z: imaginary.z, w: real }
}

pub fn relative(to: &Transform, of: &Transform) -> Transform {
    let inverse = to.rotation.conjugate();
    Transform { position: rotate(inverse, of.position - to.position), rotation: multiply(inverse, of.rotation) }
}

pub fn inverse(of: &Transform) -> Transform {
    let position = turned_half(of.rotation, -of.position, -of.rotation.w) * 2.0;
    Transform { position, rotation: of.rotation.conjugate() }
}

pub fn child(of: &Transform, own: &Transform) -> Transform {
    Transform { position: point(of, own.position), rotation: multiply(of.rotation, own.rotation) }
}

pub fn point(of: &Transform, v: Vec3) -> Vec3 {
    turned_half(of.rotation, v, of.rotation.w) * 2.0 + of.position
}

/// Intel's `rcpps`, which the game uses instead of a division. AMD's gives other bits, so it is computed here: measured
/// over every mantissa, it is the reciprocal of the middle of one of 2048 steps, rounded to 12 bits.
pub fn reciprocal_estimate(value: f32) -> f32 {
    const MANTISSA: u32 = 0x007f_ffff;
    let bits = value.to_bits();
    let sign = f32::from_bits(bits & 0x8000_0000 | 1.0_f32.to_bits());
    if !value.is_normal() {
        return if value.is_infinite() { 0.0 * sign } else { sign / 0.0 };
    }
    let middle_of_the_step = 4096 + 2 * ((bits & MANTISSA) >> 12) + 1;
    let rounded = ((1 << 26) + middle_of_the_step) / (2 * middle_of_the_step);
    let exponent = u64::from(bits >> 23 & 0xff);
    let scale = f64::from_bits((1023 + 127 - 13 - exponent) << 52);
    let result = f64::from(rounded) * scale;
    if result < f64::from(f32::MIN_POSITIVE) { 0.0 * sign } else { result as f32 * sign }
}

/// Intel's `rsqrtps`, measured over every mantissa of two octaves: one over the root of the middle of one of 1024 steps,
/// rounded to 13 bits.
pub fn reciprocal_root_estimate(value: f32) -> f32 {
    const WITHIN_A_STEP: u32 = 0x0000_1fff;
    const MIDDLE: u32 = 0x0000_1000;
    if value == 0.0 || value.is_subnormal() {
        return f32::INFINITY.copysign(value);
    }
    if value.is_nan() || value < 0.0 {
        return f32::from_bits(0xffc0_0000);
    }
    if value.is_infinite() {
        return 0.0;
    }
    let middle_of_the_step = f32::from_bits(value.to_bits() & !WITHIN_A_STEP | MIDDLE);
    let exact = f64::from(middle_of_the_step).sqrt().recip();
    let octave = f64::from_bits(exact.to_bits() & 0xfff0_0000_0000_0000);
    ((exact / octave * 4096.0).round() / 4096.0 * octave) as f32
}

impl Frame {
    pub fn of(transform: &Transform) -> Self {
        Self { rotation: Mat33::from_quat(transform.rotation), position: transform.position }
    }

    pub fn point(&self, v: Vec3) -> Vec3 {
        self.position + times(&self.rotation, v)
    }

    pub fn rotate(&self, v: Vec3) -> Vec3 {
        times(&self.rotation, v)
    }

    pub fn rotate_inverse(&self, v: Vec3) -> Vec3 {
        transpose_times(&self.rotation, v)
    }

    pub fn point_inverse(&self, v: Vec3) -> Vec3 {
        self.rotate_inverse(v - self.position)
    }

    pub fn relative(&self, of: &Self) -> Self {
        let turned = transposed(&self.rotation);
        Self {
            rotation: Mat33 { columns: of.rotation.columns.map(|column| times(&turned, column)) },
            position: transpose_times(&self.rotation, of.position - self.position),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{dot4, is_dot4_below, reciprocal_estimate, reciprocal_root_estimate};
    use crate::math::Quat;

    #[test]
    fn contact_points_stay_while_one_of_both_sums_is_at_the_limit() {
        const LIMIT: f32 = 0.9999;
        let now = Quat { x: 0.752_904, y: 0.001_149_630_6, z: 0.013_570_797, w: 0.657_989_5 };
        let then = Quat { x: 0.749_000_43, y: 0.010_975_681, z: 0.022_029_06, w: 0.662_112_3 };
        assert!(dot4(now, then) < LIMIT);
        assert!(!is_dot4_below(now, then, LIMIT));
        assert!(is_dot4_below(now, then, LIMIT + 1e-6));
    }

    #[test]
    fn the_estimate_has_the_processors_bits() {
        let measured = [
            (3.0, 0x3eaa_a000),
            (-7.5, 0xbe08_8000),
            (1e-30, 0x7149_e800),
            (1e30, 0x0da2_4000),
            (0.0, 0x7f80_0000),
            (f32::INFINITY, 0),
            (1e-39, 0x7f80_0000),
            (3e38, 0),
            (1.0, 0x3f7f_f000),
        ];
        for (value, bits) in measured {
            assert_eq!(reciprocal_estimate(value).to_bits(), bits, "of {value:e}");
        }
    }
    #[test]
    fn the_estimate_of_a_root_has_the_processors_bits() {
        let measured = [
            (1.0, 0x3f7f_f000),
            (1e30, 0x2690_2000),
            (1e-30, 0x5863_5800),
            (0.0, 0x7f80_0000),
            (1e-39, 0x7f80_0000),
            (f32::INFINITY, 0),
            (-1.0, 0xffc0_0000),
        ];
        for (value, bits) in measured {
            assert_eq!(reciprocal_root_estimate(value).to_bits(), bits, "of {value:e}");
        }
    }
}

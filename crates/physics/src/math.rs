//! Every operation keeps PhysX's order of evaluation: a different order rounds differently.

use std::ops::{Add, AddAssign, Index, Mul, MulAssign, Neg, Sub, SubAssign};

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Vec3 {
    pub x: f32,
    pub y: f32,
    pub z: f32,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Quat {
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub w: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mat33 {
    pub columns: [Vec3; 3],
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Transform {
    pub rotation: Quat,
    pub position: Vec3,
}

pub const fn vec3(x: f32, y: f32, z: f32) -> Vec3 {
    Vec3 { x, y, z }
}

impl Index<usize> for Vec3 {
    type Output = f32;

    fn index(&self, axis: usize) -> &f32 {
        [&self.x, &self.y, &self.z][axis]
    }
}

/// The engine simulates with flush to zero: a result too small for a normal number becomes zero and keeps its sign.
fn flushed(value: f32) -> f32 {
    if value.is_subnormal() { 0.0_f32.copysign(value) } else { value }
}

impl Vec3 {
    pub const ZERO: Self = vec3(0.0, 0.0, 0.0);

    #[must_use]
    pub fn flushed(self) -> Self {
        self.map(flushed)
    }

    pub fn dot(self, other: Self) -> f32 {
        self.x * other.x + self.y * other.y + self.z * other.z
    }

    #[must_use]
    pub fn cross(self, other: Self) -> Self {
        vec3(
            self.y * other.z - self.z * other.y,
            self.z * other.x - self.x * other.z,
            self.x * other.y - self.y * other.x,
        )
    }

    #[must_use]
    pub fn multiply(self, other: Self) -> Self {
        vec3(self.x * other.x, self.y * other.y, self.z * other.z)
    }

    pub fn magnitude_squared(self) -> f32 {
        self.dot(self)
    }

    pub fn magnitude(self) -> f32 {
        self.magnitude_squared().sqrt()
    }

    pub fn is_the_same_as(self, other: Self) -> bool {
        const SQUARE_OF_THE_LEAST_DIFFERENCE_A_SCRIPT_SEES: f32 = 9.999_999_4e-11;
        let square = |difference: f32| f64::from(difference) * f64::from(difference);
        let difference = self - other;
        square(difference.x) + square(difference.y) + square(difference.z)
            < SQUARE_OF_THE_LEAST_DIFFERENCE_A_SCRIPT_SEES.into()
    }

    pub fn to_array(self) -> [f32; 3] {
        [self.x, self.y, self.z]
    }

    #[must_use]
    pub fn from_array([x, y, z]: [f32; 3]) -> Self {
        vec3(x, y, z)
    }

    #[must_use]
    pub fn map(self, change: impl Fn(f32) -> f32) -> Self {
        vec3(change(self.x), change(self.y), change(self.z))
    }
}

impl Add for Vec3 {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        vec3(self.x + other.x, self.y + other.y, self.z + other.z)
    }
}

impl Sub for Vec3 {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        vec3(self.x - other.x, self.y - other.y, self.z - other.z)
    }
}

impl Mul<f32> for Vec3 {
    type Output = Self;

    fn mul(self, factor: f32) -> Self {
        vec3(self.x * factor, self.y * factor, self.z * factor)
    }
}

impl Neg for Vec3 {
    type Output = Self;

    fn neg(self) -> Self {
        vec3(-self.x, -self.y, -self.z)
    }
}

impl AddAssign for Vec3 {
    fn add_assign(&mut self, other: Self) {
        *self = *self + other;
    }
}

impl SubAssign for Vec3 {
    fn sub_assign(&mut self, other: Self) {
        *self = *self - other;
    }
}

impl MulAssign<f32> for Vec3 {
    fn mul_assign(&mut self, factor: f32) {
        *self = *self * factor;
    }
}

impl Quat {
    pub const IDENTITY: Self = Self { x: 0.0, y: 0.0, z: 0.0, w: 1.0 };

    #[must_use]
    pub fn flushed(self) -> Self {
        Self { x: flushed(self.x), y: flushed(self.y), z: flushed(self.z), w: flushed(self.w) }
    }

    pub fn magnitude_squared(self) -> f32 {
        self.x * self.x + self.y * self.y + self.z * self.z + self.w * self.w
    }

    #[must_use]
    pub fn normalized(self) -> Self {
        self * (1.0 / self.magnitude_squared().sqrt())
    }

    #[must_use]
    pub fn conjugate(self) -> Self {
        Self { x: -self.x, y: -self.y, z: -self.z, w: self.w }
    }

    #[must_use]
    pub fn rotate(self, v: Vec3) -> Vec3 {
        let (vx, vy, vz) = (2.0 * v.x, 2.0 * v.y, 2.0 * v.z);
        let w2 = self.w * self.w - 0.5;
        let dot2 = self.x * vx + self.y * vy + self.z * vz;
        vec3(
            vx * w2 + (self.y * vz - self.z * vy) * self.w + self.x * dot2,
            vy * w2 + (self.z * vx - self.x * vz) * self.w + self.y * dot2,
            vz * w2 + (self.x * vy - self.y * vx) * self.w + self.z * dot2,
        )
    }

    #[must_use]
    pub fn rotate_inverse(self, v: Vec3) -> Vec3 {
        let (vx, vy, vz) = (2.0 * v.x, 2.0 * v.y, 2.0 * v.z);
        let w2 = self.w * self.w - 0.5;
        let dot2 = self.x * vx + self.y * vy + self.z * vz;
        vec3(
            vx * w2 - (self.y * vz - self.z * vy) * self.w + self.x * dot2,
            vy * w2 - (self.z * vx - self.x * vz) * self.w + self.y * dot2,
            vz * w2 - (self.x * vy - self.y * vx) * self.w + self.z * dot2,
        )
    }
}

impl Mul for Quat {
    type Output = Self;

    fn mul(self, q: Self) -> Self {
        Self {
            x: self.w * q.x + q.w * self.x + self.y * q.z - q.y * self.z,
            y: self.w * q.y + q.w * self.y + self.z * q.x - q.z * self.x,
            z: self.w * q.z + q.w * self.z + self.x * q.y - q.x * self.y,
            w: self.w * q.w - self.x * q.x - self.y * q.y - self.z * q.z,
        }
    }
}

impl Mul<f32> for Quat {
    type Output = Self;

    fn mul(self, factor: f32) -> Self {
        Self { x: self.x * factor, y: self.y * factor, z: self.z * factor, w: self.w * factor }
    }
}

impl Add for Quat {
    type Output = Self;

    fn add(self, q: Self) -> Self {
        Self { x: self.x + q.x, y: self.y + q.y, z: self.z + q.z, w: self.w + q.w }
    }
}

impl Mat33 {
    #[must_use]
    pub fn transposed(&self) -> Self {
        let [x, y, z] = self.columns;
        Self { columns: [vec3(x.x, y.x, z.x), vec3(x.y, y.y, z.y), vec3(x.z, y.z, z.z)] }
    }

    pub fn from_quat(q: Quat) -> Self {
        let (x2, y2, z2) = (q.x + q.x, q.y + q.y, q.z + q.z);
        let (xx, yy, zz) = (x2 * q.x, y2 * q.y, z2 * q.z);
        let (xy, xz, xw) = (x2 * q.y, x2 * q.z, x2 * q.w);
        let (yz, yw, zw) = (y2 * q.z, y2 * q.w, z2 * q.w);
        Self {
            columns: [
                vec3(1.0 - yy - zz, xy + zw, xz - yw),
                vec3(xy - zw, 1.0 - xx - zz, yz + xw),
                vec3(xz + yw, yz - xw, 1.0 - xx - yy),
            ],
        }
    }

    #[must_use]
    pub fn transform(&self, v: Vec3) -> Vec3 {
        let [a, b, c] = self.columns;
        a * v.x + b * v.y + c * v.z
    }
}

impl Transform {
    pub const IDENTITY: Self = Self { rotation: Quat::IDENTITY, position: Vec3::ZERO };

    #[must_use]
    pub fn point(&self, local: Vec3) -> Vec3 {
        self.rotation.rotate(local) + self.position
    }

    #[must_use]
    pub fn child(&self, local: &Self) -> Self {
        Self { rotation: self.rotation * local.rotation, position: self.point(local.position) }
    }

    #[must_use]
    pub fn within(&self, other: &Self) -> Self {
        Self {
            rotation: self.rotation.conjugate() * other.rotation,
            position: self.rotation.rotate_inverse(other.position - self.position),
        }
    }

    #[must_use]
    pub fn inverse(&self) -> Self {
        Self { rotation: self.rotation.conjugate(), position: self.rotation.rotate_inverse(-self.position) }
    }
}

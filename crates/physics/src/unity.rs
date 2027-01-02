//! Unity's own order of evaluation, measured on every body of the game's 120 maps: another order gives other last bits.

use serde::{Deserialize, Serialize};

use crate::body::UNIT;
use crate::capsule::Capsule;
use crate::joint::Freedom;
use crate::math::{Mat33, Quat, Transform, Vec3, vec3};
use crate::rotations::of_matrix;
pub use crate::rotations::{
    about_an_axis, between, euler_degrees, from_euler_degrees, look_along, look_with_up, rotate_in_the_world,
};
use crate::scene::Form;
use crate::sse::{reciprocal_estimate, reciprocal_root_estimate};

const LEAST_LENGTH: f32 = 1e-5;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Local {
    pub position: Vec3,
    pub rotation: Quat,
    pub scale: Vec3,
}

fn place_below(own: Local, parents: &[Local]) -> Transform {
    let own = Transform { rotation: own.rotation, position: own.position };
    parents.iter().fold(own, |found, parent| Transform {
        position: turned(parent.rotation, found.position.multiply(parent.scale)) + parent.position,
        rotation: turned_with_the_parent(parent.rotation, mirrored(found.rotation, parent.scale)),
    })
}

/// The engine adds up the negative of this product and turns it around, which decides the sign of a zero.
fn turned_with_the_parent(p: Quat, q: Quat) -> Quat {
    Quat {
        x: -(((q.y * p.z - q.z * p.y) - p.w * q.x) - p.x * q.w),
        y: -(((q.z * p.x - q.x * p.z) - p.w * q.y) - p.y * q.w),
        z: -(((q.x * p.y - q.z * p.w) - p.z * q.w) - p.x * q.y),
        w: ((q.w * p.w - q.x * p.x) - p.z * q.z) - p.y * q.y,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Object {
    own_and_parents: Vec<Local>,
}

impl Object {
    pub fn new(own: Local, parents: impl IntoIterator<Item = Local>) -> Self {
        Self { own_and_parents: std::iter::once(own).chain(parents).collect() }
    }

    pub fn alone(place: &Transform) -> Self {
        Self::new(Local { position: place.position, rotation: place.rotation, scale: UNIT }, [])
    }

    pub fn world() -> Self {
        Self { own_and_parents: vec![] }
    }

    pub fn own(&self) -> Local {
        self.own_and_parents[0]
    }

    pub fn move_the_root_by(&mut self, by: Vec3) {
        if let Some(root) = self.own_and_parents.last_mut() {
            root.position += by;
        }
    }

    #[must_use]
    pub fn holding(&self, own: Local) -> Self {
        Self::new(own, self.own_and_parents.iter().copied())
    }

    pub fn place(&self) -> Transform {
        let place = self.own_and_parents.split_first().map(|(own, parents)| place_below(*own, parents));
        place.unwrap_or(Transform::IDENTITY)
    }

    pub fn place_of_a_child(&self, own: Local) -> Transform {
        place_below(own, &self.own_and_parents)
    }

    pub fn pose(&self) -> Transform {
        let place = self.place();
        Transform { rotation: pose_rotation(place.rotation), ..place }
    }

    pub fn still_pose(&self) -> Transform {
        let place = self.place();
        Transform { rotation: place.rotation.normalized(), ..place }
    }

    pub fn point(&self, local: Vec3) -> Vec3 {
        self.own_and_parents
            .iter()
            .fold(local, |point, step| turned(step.rotation, point.multiply(step.scale)) + step.position)
    }

    pub fn local(&self, place: &Transform, scale: Vec3) -> Local {
        let steps = self.own_and_parents.iter().rev();
        let rotation = steps
            .fold(place.rotation, |q, step| mirrored(turned_with_the_parent(step.rotation.conjugate(), q), step.scale));
        Local { position: self.inverse_point(place.position), rotation: stored_rotation(rotation), scale }
    }

    /// Unity takes what is stretched out of the old rotation, puts it back in and takes it out of the new one. Rotations
    /// are not quite of unit length, so the scale changes a little even where nothing has to.
    pub fn taking_in(&self, other: &Self) -> Local {
        let place = other.place();
        let turn = matrix(place.rotation);
        let upright = other.stretch().columns.map(|side| through(&turn.transposed(), side));
        let mut sides = upright.map(|side| through(&turn, side));
        for step in self.own_and_parents.iter().rev() {
            let shrink = step.scale.map(reciprocal);
            let back = Mat33 { columns: matrix(step.rotation).transposed().columns.map(|side| side.multiply(shrink)) };
            sides = sides.map(|side| through(&back, side));
        }
        let own = self.local(&place, UNIT);
        let back = matrix(own.rotation).transposed();
        let [x, y, z] = sides.map(|side| through(&back, side));
        Local { scale: vec3(x.x, y.y, z.z), ..own }
    }

    #[must_use]
    pub fn with_scale(&self, scale: Vec3) -> Self {
        Self::new(Local { scale, ..self.own() }, self.own_and_parents[1..].iter().copied())
    }

    #[must_use]
    pub fn with_the_root_scaled(&self, scale: Vec3) -> Self {
        let mut scaled = self.clone();
        if let Some(root) = scaled.own_and_parents.last_mut() {
            root.scale = scale;
        }
        scaled
    }

    #[must_use]
    pub fn holding_at(&self, place: &Transform, scale: Vec3) -> Self {
        self.holding(self.local(place, scale))
    }

    pub(crate) fn standing_at(&self, Local { position, rotation, .. }: &Local) -> Self {
        let mut moved = self.clone();
        (moved.own_and_parents[0].position, moved.own_and_parents[0].rotation) = (*position, *rotation);
        moved
    }

    #[must_use]
    pub fn moved_to(&self, place: &Transform) -> Self {
        let above = Self { own_and_parents: self.own_and_parents[1..].to_vec() };
        above.holding_at(place, self.own().scale)
    }

    /// Unity keeps a place relative to the parent, so a place that is set comes back with other last bits.
    pub fn kept(&self, place: &Transform) -> Transform {
        let local = self.local(place, UNIT);
        let rotation =
            self.own_and_parents.iter().fold(local.rotation, |q, step| turned_with_the_parent(step.rotation, q));
        Transform { position: self.point(local.position), rotation }
    }

    pub fn turned(&self, direction: Vec3) -> Vec3 {
        let Some((own, parents)) = self.own_and_parents.split_first() else { return direction };
        let below = turned(own.rotation, direction);
        parents.iter().fold(below, |v, parent| turned(parent.rotation, v.multiply(signs(parent.scale))))
    }

    pub fn turned_back(&self, direction: Vec3) -> Vec3 {
        let Some((own, parents)) = self.own_and_parents.split_first() else { return direction };
        let below = parents
            .iter()
            .rev()
            .fold(direction, |v, parent| turned(parent.rotation.conjugate(), v).multiply(signs(parent.scale)));
        turned(own.rotation.conjugate(), below)
    }

    pub fn inverse_point(&self, world: Vec3) -> Vec3 {
        self.own_and_parents.iter().rev().fold(world, |point, step| {
            turned(step.rotation.conjugate(), point - step.position).multiply(step.scale.map(reciprocal))
        })
    }

    pub(crate) fn depth(&self) -> usize {
        self.own_and_parents.len()
    }

    fn stretch(&self) -> Mat33 {
        let shapes = self.own_and_parents.iter().map(stretched);
        let whole = shapes.reduce(|inner, outer| Mat33 { columns: inner.columns.map(|side| through(&outer, side)) });
        whole.unwrap_or(matrix(Quat::IDENTITY))
    }

    /// Unity places what is drawn by the matrix of its object, which ends in other last bits than [`Self::point`].
    pub fn middle_of_looks(&self, local: Vec3) -> Vec3 {
        let [x, y, z] = self.stretch().columns;
        ((x * local.x + y * local.y) + z * local.z) + self.matrix_of_looks().1
    }

    /// The position in the matrix goes through the matrices of the parents, not through their rotations as
    /// [`Self::place`] does.
    pub fn matrix_of_looks(&self) -> (Mat33, Vec3) {
        let mut steps = self.own_and_parents.iter();
        let own = steps.next().map_or(vec3(0.0, 0.0, 0.0), |own| own.position);
        let position = steps.fold(own, |position, parent| through(&stretched(parent), position) + parent.position);
        (self.stretch(), position)
    }

    fn inverse_matrix(&self) -> (Mat33, Vec3) {
        let inverse = |step: &Local| {
            let shrink = step.scale.map(reciprocal);
            Mat33 { columns: matrix(step.rotation).transposed().columns.map(|side| side.multiply(shrink)) }
        };
        let in_order = |outer: &Mat33, side: Vec3| {
            let [x, y, z] = outer.columns;
            (x * side.x + y * side.y) + z * side.z
        };
        let mut steps = self.own_and_parents.iter();
        let Some(own) = steps.next() else { return (matrix(Quat::IDENTITY), vec3(0.0, 0.0, 0.0)) };
        let back = inverse(own);
        let away = in_order(&back, -own.position);
        steps.fold((back, away), |(back, away), parent| {
            let above = inverse(parent);
            let [x, y, z] = above.columns;
            let start = (z * -parent.position.z + y * -parent.position.y) + x * -parent.position.x;
            (Mat33 { columns: above.columns.map(|side| in_order(&back, side)) }, in_order(&back, start) + away)
        })
    }

    /// Unity takes the bounds of a mesh to the world and back again, and that moves their top by some last digits.
    pub fn top_of_its_mesh(&self, half_height: f32) -> f32 {
        let (looks, place) = self.matrix_of_looks();
        let (back, away) = self.inverse_matrix();
        let [x, y, z] = back.columns;
        let height = |side: Vec3| (side.y * y.y + side.x * x.y) + side.z * z.y;
        let [x, y, z] = looks.columns.map(|side| (height(side) * half_height).abs());
        ((x + y) + z) + (height(place) + away.y)
    }

    pub fn scale(&self) -> Vec3 {
        let [x, y, z] = self.stretch().columns;
        let [a, b, c] = matrix(self.place().rotation).columns;
        let along = |axis: Vec3, side: Vec3| {
            let part = axis.multiply(side);
            (part.y + part.z) + part.x
        };
        vec3(along(a, x), along(b, y), along(c, z))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Outline {
    Box { size: Vec3 },
    Sphere { radius: f32 },
    Capsule { radius: f32, height: f32, direction: usize },
}

pub fn form(object: &Object, outline: Outline) -> Form {
    let scale = object.scale();
    let [x, y, z] = [scale.x, scale.y, scale.z].map(f32::abs);
    match outline {
        Outline::Box { size } => {
            let half = size.map(f32::abs).multiply(vec3(x, y, z)) * 0.5;
            Form::Box { half: half.map(|half| half.max(f32::EPSILON)) }
        }
        Outline::Sphere { radius } => Form::Sphere { radius: (radius * x.max(y).max(z)).max(LEAST_LENGTH) },
        // A quirk of Unity: whatever the direction, the height follows the y scale and the radius the other two.
        Outline::Capsule { radius, height, .. } => {
            let radius = radius * x.max(z);
            let between = ((height * y).max(LEAST_LENGTH) - radius * 2.0).max(LEAST_LENGTH);
            Form::Capsule(Capsule { radius: radius.max(LEAST_LENGTH), half_height: between * 0.5 })
        }
    }
}

pub fn place_in_body(body: &Object, object: &Object, center: Vec3, outline: Outline) -> Transform {
    let (held, world, own) = (body.place(), object.point(center), object.place().rotation);
    let turn = match outline {
        Outline::Capsule { direction, .. } => capsule_along(direction, own),
        _ => own,
    };
    let [x, y, z] = matrix(held.rotation).columns;
    let inverse = |axis: Vec3| {
        let away = -((axis.y * held.position.y + axis.z * held.position.z) + axis.x * held.position.x);
        ((axis.x * world.x + axis.y * world.y) + axis.z * world.z) + away
    };
    let local = |axis: Vec3| vec3(sum(x.multiply(axis)), sum(y.multiply(axis)), sum(z.multiply(axis)));
    Transform {
        position: vec3(inverse(x), inverse(y), inverse(z)),
        rotation: of_matrix(&Mat33 { columns: matrix(turn).columns.map(local) }).normalized(),
    }
}

pub fn place_in_world(object: &Object, center: Vec3, outline: Outline) -> Transform {
    let pose = object.still_pose();
    let turn = match outline {
        Outline::Capsule { direction, .. } => capsule_along(direction, Quat::IDENTITY),
        _ => Quat::IDENTITY,
    };
    pose.child(&Transform { position: center.multiply(object.scale()), rotation: turn })
}

/// Unity makes a body's rotation unit length when it hands it over, and the engine does it once more. An object
/// without a body gets only the first.
pub fn pose_rotation(q: Quat) -> Quat {
    q.normalized().normalized()
}

pub(crate) fn product(a: Quat, b: Quat) -> Quat {
    Quat {
        x: ((a.y * b.z - a.z * b.y) + a.w * b.x) + a.x * b.w,
        y: ((a.z * b.x - a.x * b.z) + a.w * b.y) + a.y * b.w,
        z: ((a.w * b.z - a.y * b.x) + a.z * b.w) + a.x * b.y,
        w: ((a.w * b.w - a.x * b.x) - a.z * b.z) - a.y * b.y,
    }
}

fn turned(q: Quat, v: Vec3) -> Vec3 {
    let (x2, y2, z2) = (q.x + q.x, q.y + q.y, q.z + q.z);
    let (xx, yy, zz) = (q.x * x2, q.y * y2, q.z * z2);
    let (xy, xz, yz) = (q.x * y2, q.x * z2, q.y * z2);
    let (wx, wy, wz) = (q.w * x2, q.w * y2, q.w * z2);
    let by_x = vec3(-(yy + zz), xy + wz, xz - wy) * v.x;
    let by_y = vec3(xy - wz, -(xx + zz), yz + wx) * v.y;
    let by_z = vec3(xz + wy, yz - wx, -(xx + yy)) * v.z;
    (v + by_x) + (by_y + by_z)
}

pub fn turned_back(q: Quat, v: Vec3) -> Vec3 {
    turned(q.conjugate(), v)
}

/// Unity refines `rcpps` twice, and the first time from a little more than two so that the inverse of one stays one.
pub fn reciprocal(value: f32) -> f32 {
    const A_LITTLE_OVER_TWO: f32 = f32::from_bits(0x4000_0002);
    let estimate = reciprocal_estimate(value);
    let closer = (A_LITTLE_OVER_TWO - estimate * value) * estimate;
    (2.0 - closer * value) * closer
}

pub fn reciprocal_root(square: f32) -> f32 {
    const BELOW_ONE: f32 = f32::from_bits(0x3f7f_fffd);
    const ABOVE_THREE: f32 = f32::from_bits(0x4040_0001);
    let estimate = (BELOW_ONE * reciprocal_root_estimate(square)).min(f32::MAX);
    (ABOVE_THREE - estimate * square * estimate) * (0.5 * estimate)
}

fn stretched(step: &Local) -> Mat33 {
    let [x, y, z] = matrix(step.rotation).columns;
    Mat33 { columns: [x * step.scale.x, y * step.scale.y, z * step.scale.z] }
}

fn through(outer: &Mat33, side: Vec3) -> Vec3 {
    let [x, y, z] = outer.columns;
    (y * side.y + z * side.z) + x * side.x
}

fn signs(scale: Vec3) -> Vec3 {
    scale.map(|part| if part < 0.0 { -1.0 } else { 1.0 })
}

fn mirrored(q: Quat, scale: Vec3) -> Quat {
    let sign = signs(scale);
    Quat { x: q.x * (sign.y * sign.z), y: q.y * (sign.x * sign.z), z: q.z * (sign.x * sign.y), w: q.w }
}

fn matrix(q: Quat) -> Mat33 {
    let (x2, y2, z2) = (q.x + q.x, q.y + q.y, q.z + q.z);
    let (xx, yy, zz) = (q.x * x2, q.y * y2, q.z * z2);
    let (xy, xz, yz) = (q.x * y2, q.x * z2, q.y * z2);
    let (wx, wy, wz) = (q.w * x2, q.w * y2, q.w * z2);
    let columns = [
        vec3(1.0 - (yy + zz), xy + wz, xz - wy),
        vec3(xy - wz, 1.0 - (xx + zz), yz + wx),
        vec3(xz + wy, yz - wx, 1.0 - (xx + yy)),
    ];
    Mat33 { columns }
}

pub const TURNS_PER_RADIAN: f32 = f32::from_bits(0x3e22_f983);
const RADIANS_PER_DEGREE: f32 = f32::from_bits(0x3c8e_fa35);
const WAVE: [u32; 5] = [0x40c9_0fda, 0xc225_5ddc, 0x42a3_3422, 0xc299_2322, 0x421e_a0cd];

pub fn wave(turns: f32) -> f32 {
    let [first, third, fifth, seventh, ninth] = WAVE.map(f32::from_bits);
    let left = 0.25 - (turns - turns.round_ties_even()).abs();
    let square = left * left;
    let fourth_power = square * square;
    let high = (seventh * square + fifth) * fourth_power + (third * square + first);
    (high + fourth_power * fourth_power * ninth) * left
}

/// The animator has a sine of its own, a polynomial over whole turns.
pub fn from_animated_degrees(degrees: Vec3) -> Quat {
    let turns = degrees.map(|degrees| 0.5 * (degrees * RADIANS_PER_DEGREE) * TURNS_PER_RADIAN);
    let [sx, sy, sz] = turns.map(|turns| wave(turns + -0.25)).to_array();
    let [cx, cy, cz] = turns.map(wave).to_array();
    Quat {
        x: cy * (sx * cz) + sy * (cx * sz),
        y: -(cy * (sx * sz)) + sy * (cx * cz),
        z: cy * (cx * sz) - sy * (sx * cz),
        w: cy * (cx * cz) + sy * (sx * sz),
    }
}

/// Unity's lanes add the squares in two ways, so x and z can be divided by another length than y and w.
pub fn stored_rotation(q: Quat) -> Quat {
    let (xx, yy, zz, ww) = (q.x * q.x, q.y * q.y, q.z * q.z, q.w * q.w);
    let even = ((xx + yy) + (zz + ww)).sqrt();
    let odd = ((yy + zz) + (ww + xx)).sqrt();
    Quat { x: q.x / even, y: q.y / odd, z: q.z / even, w: q.w / odd }
}

pub fn radians(degrees: f32) -> f32 {
    degrees / 180.0 * std::f32::consts::PI
}

pub fn allowed_swing(freedom: Freedom, most_degrees: f32) -> Freedom {
    if freedom == Freedom::Limited && most_degrees == 0.0 { Freedom::Locked } else { freedom }
}

pub struct Anchors {
    pub own: Vec3,
    pub connected: Option<Vec3>,
    pub axis: Vec3,
    pub secondary: Vec3,
}

fn across(axis: Vec3) -> Vec3 {
    if axis.z.abs() > std::f32::consts::FRAC_1_SQRT_2 {
        let length = (axis.y * axis.y + axis.z * axis.z).sqrt();
        vec3(0.0, -axis.z / length, axis.y / length)
    } else {
        let length = (axis.x * axis.x + axis.y * axis.y).sqrt();
        vec3(-axis.y / length, axis.x / length, 0.0)
    }
}

/// Unity goes through the world for both bodies, and turns a direction once per parent instead of once for all of them.
pub fn joint_frames(body: &Object, other: Option<&Object>, anchors: &Anchors) -> [Transform; 2] {
    let at = body.point(anchors.own);
    let x = direction(anchors.axis);
    let aside = anchors.secondary - x * x.dot(anchors.secondary);
    let y = if aside.magnitude() > SHORTEST { direction(aside) } else { across(x) };
    let world = [body.turned(x), body.turned(y)];
    let there = match (other, anchors.connected) {
        (Some(other), kept) => {
            let kept = kept.unwrap_or_else(|| other.inverse_point(at));
            frame_in(other, other.point(kept), world)
        }
        (None, kept) => Transform { rotation: frame_rotation(world), position: kept.unwrap_or(at) },
    };
    [frame_in(body, at, world), there]
}

const SHORTEST: f32 = 1e-5;

fn direction(v: Vec3) -> Vec3 {
    let length = v.magnitude();
    v.map(|part| part / length)
}

fn frame_in(body: &Object, at: Vec3, world: [Vec3; 2]) -> Transform {
    Transform {
        rotation: frame_rotation(world.map(|axis| body.turned_back(axis))),
        position: body.turned_back(at - body.place().position),
    }
}

fn frame_rotation([x, y]: [Vec3; 2]) -> Quat {
    from_axes([x, y, x.cross(y)]).normalized().normalized()
}

fn from_axes([x, y, z]: [Vec3; 3]) -> Quat {
    let trace = x.x + y.y + z.z;
    if trace >= 0.0 {
        let root = (trace + 1.0).sqrt();
        let share = 0.5 / root;
        return Quat { x: (y.z - z.y) * share, y: (z.x - x.z) * share, z: (x.y - y.x) * share, w: 0.5 * root };
    }
    if x.x >= y.y && x.x >= z.z {
        let root = ((x.x - (y.y + z.z)) + 1.0).sqrt();
        let share = 0.5 / root;
        return Quat { x: 0.5 * root, y: (x.y + y.x) * share, z: (x.z + z.x) * share, w: (y.z - z.y) * share };
    }
    if y.y >= z.z {
        let root = ((y.y - (z.z + x.x)) + 1.0).sqrt();
        let share = 0.5 / root;
        return Quat { x: (y.x + x.y) * share, y: 0.5 * root, z: (z.y + y.z) * share, w: (z.x - x.z) * share };
    }
    let root = ((z.z - (x.x + y.y)) + 1.0).sqrt();
    let share = 0.5 / root;
    Quat { x: (z.x + x.z) * share, y: (z.y + y.z) * share, z: 0.5 * root, w: (x.y - y.x) * share }
}

fn sum(v: Vec3) -> f32 {
    (v.x + v.y) + v.z
}

fn capsule_along(axis: usize, object: Quat) -> Quat {
    let half = std::f32::consts::FRAC_1_SQRT_2;
    match axis {
        0 => object,
        1 => product(object, Quat { x: 0.0, y: 0.0, z: -half, w: half }),
        _ => product(object, Quat { x: 0.0, y: half, z: 0.0, w: half }),
    }
}

#[cfg(test)]
mod tests {
    use super::{Local, Object, Outline, UNIT, form, from_animated_degrees, from_euler_degrees, stored_rotation};
    use crate::math::{Quat, Transform, vec3};
    use crate::scene::Form;

    #[test]
    fn nothing_shrinks_below_the_least_size_of_the_engine() {
        let tiny = Object::world().holding_at(&Transform::IDENTITY, vec3(1e-9, 1e-9, 1e-9));
        let size = vec3(1.0, 2.0, 3.0);
        assert!(
            matches!(form(&tiny, Outline::Box { size }), Form::Box { half } if half == vec3(1.0, 1.0, 1.0) * f32::EPSILON)
        );
        assert!(
            matches!(form(&tiny, Outline::Sphere { radius: 1.0 }), Form::Sphere { radius } if radius.to_bits() == 1e-5_f32.to_bits())
        );
    }

    #[test]
    fn the_top_of_a_mesh_comes_back_from_the_world_with_other_last_digits() {
        let [x, y, z, w] = [0x3a98_7cb8, 0x3f5b_6d27, 0xbf03_dd08, 0x3a2b_d192].map(f32::from_bits);
        let position = vec3(0.0, f32::from_bits(0xc10d_203c), f32::from_bits(0x3e60_591f));
        let turned =
            Local { position, rotation: Quat { x, y, z, w }, scale: vec3(0.458_006_5, 0.458_006_44, 0.458_006_44) };
        assert_eq!(Object::world().holding(turned).top_of_its_mesh(0.5).to_bits(), 0x3f00_0002);
    }

    #[test]
    fn a_rotation_under_a_mirrored_parent_comes_back() {
        let rotation = from_euler_degrees([10.0, 0.0, 25.0]);
        let parent = Object::new(Local { position: vec3(1.0, 2.0, 3.0), rotation, scale: vec3(2.0, -1.0, 1.0) }, []);
        let set = Transform { position: vec3(4.0, 5.0, 6.0), rotation: from_euler_degrees([20.0, 30.0, 40.0]) };
        let back = parent.holding_at(&set, UNIT).place().rotation;
        let (set, back) = (set.rotation, back);
        let apart = [set.x - back.x, set.y - back.y, set.z - back.z, set.w - back.w].map(f32::abs);
        assert!(apart.iter().all(|apart| *apart < 1e-6), "{set:?} came back as {back:?}");
    }

    #[test]
    fn a_plant_on_an_upright_block_has_the_signs_of_the_recorded_zeros() {
        let recorded = [0x8000_0000, 0xbf35_04f7, 0x8000_0000, 0x3f35_04f1];
        let [x, y, z, w] = recorded.map(f32::from_bits);
        let block = Object::alone(&Transform::IDENTITY);
        let plant = block.holding_at(&Transform { rotation: Quat { x, y, z, w }, ..Transform::IDENTITY }, UNIT);
        let Quat { x, y, z, w } = plant.place().rotation;
        assert_eq!([x, y, z, w].map(f32::to_bits), recorded);
    }

    #[test]
    fn a_mirror_turns_a_direction_over_like_the_points_below_it() {
        const QUARTER: f32 = std::f32::consts::FRAC_1_SQRT_2;
        let about_y = Quat { x: 0.0, y: -QUARTER, z: 0.0, w: QUARTER };
        let mirror = Local { position: vec3(0.0, 1.0, 0.0), rotation: about_y, scale: vec3(1.0, 1.0, -1.0) };
        let own = Local { position: vec3(0.0, 2.0, 3.0), rotation: about_y, scale: UNIT };
        let object = Object::new(own, [mirror]);
        for direction in [vec3(1.0, 0.0, 0.0), vec3(0.0, 1.0, 0.0), vec3(0.0, 0.0, 1.0)] {
            let there = object.turned(direction);
            let wanted = object.point(direction) - object.place().position;
            assert!((there - wanted).magnitude() < 1e-6, "{direction:?}: {there:?} for {wanted:?}");
            assert!((object.turned_back(there) - direction).magnitude() < 1e-6, "{direction:?}");
        }
    }

    #[test]
    fn animated_turns_have_the_bits_of_the_engine() {
        let recorded = [
            (0xc16e_88a7, [0xbe04_d8cd, 0x3f7d_d627]),
            (0xc16a_4399, [0xbe02_7b5f, 0x3f7d_e9c7]),
            (0xc163_6256, [0xbdfd_56fe, 0x3f7e_08a7]),
        ];
        for (degrees, wanted) in recorded {
            let turned = stored_rotation(from_animated_degrees(vec3(0.0, 0.0, f32::from_bits(degrees))));
            assert_eq!([turned.x, turned.y, turned.z, turned.w].map(f32::to_bits), [0, 0, wanted[0], wanted[1]]);
        }
    }
}

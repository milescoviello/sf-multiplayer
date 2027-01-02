use glam::{Affine3A, Mat3A, Vec3A};
use sf_physics::math::{Mat33, Quat, Transform, Vec3};
use sf_physics::unity::{Local, Object, reciprocal};

const AS_LARGE: Vec3 = Vec3 { x: 1.0, y: 1.0, z: 1.0 };

/// The engine multiplies from the element up to the root, and its inverse is a product of inverses. A general inverse or
/// another order ends in other last bits, and letters then stand a hair beside.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Branch {
    own_and_parents: Vec<Local>,
}

fn affine(Mat33 { columns }: Mat33, at: Vec3) -> Affine3A {
    let [x, y, z] = columns.map(|side| Vec3A::from_array(side.to_array()));
    Affine3A { matrix3: Mat3A::from_cols(x, y, z), translation: Vec3A::from_array(at.to_array()) }
}

fn object(steps: &[Local]) -> Object {
    steps.split_first().map_or_else(Object::world, |(own, parents)| Object::new(*own, parents.iter().copied()))
}

fn back(step: &Local) -> [Vec3; 3] {
    const NOTHING: f32 = 1e-9;
    let turned_back = Local { position: Vec3::ZERO, rotation: step.rotation.conjugate(), scale: AS_LARGE };
    let shrink = step.scale.map(|size| reciprocal(if size.abs() < NOTHING { 1.0 } else { size }));
    Object::new(turned_back, []).matrix_of_looks().0.columns.map(|side| side.multiply(shrink))
}

fn through([x, y, z]: [Vec3; 3], of: Vec3) -> Vec3 {
    (x * of.x + y * of.y) + z * of.z
}

impl FromIterator<Local> for Branch {
    fn from_iter<T: IntoIterator<Item = Local>>(own_and_parents: T) -> Self {
        Self { own_and_parents: own_and_parents.into_iter().collect() }
    }
}

impl Branch {
    #[must_use]
    pub fn holding(&self, own: Local) -> Self {
        Self { own_and_parents: std::iter::once(own).chain(self.own_and_parents.iter().copied()).collect() }
    }

    pub fn local_position(&self) -> Vec3 {
        self.own_and_parents[0].position
    }

    pub fn set_local_position(&mut self, to: Vec3) {
        self.own_and_parents[0].position = to;
    }

    pub fn place(&self) -> Transform {
        object(&self.own_and_parents).place()
    }

    pub fn point(&self, local: Vec3) -> Vec3 {
        object(&self.own_and_parents).point(local)
    }

    pub fn inverse_point(&self, at: Vec3) -> Vec3 {
        object(&self.own_and_parents).inverse_point(at)
    }

    pub fn put_at(&mut self, at: Vec3) {
        let parents = object(&self.own_and_parents[1..]);
        self.set_local_position(parents.inverse_point(at));
    }

    pub fn turn_to(&mut self, rotation: Quat) {
        let parents = object(&self.own_and_parents[1..]);
        let place = Transform { position: Vec3::ZERO, rotation };
        self.own_and_parents[0].rotation = parents.local(&place, AS_LARGE).rotation;
    }

    pub fn world_from_local(&self) -> Affine3A {
        let (turned, at) = object(&self.own_and_parents).matrix_of_looks();
        affine(turned, at)
    }

    pub fn local_from_world(&self) -> Affine3A {
        let Some((own, parents)) = self.own_and_parents.split_first() else { return Affine3A::IDENTITY };
        let first = back(own);
        let start = (first, through(first, -own.position));
        let (columns, at) = parents.iter().fold(start, |(columns, at), parent| {
            let step = back(parent);
            let Vec3 { x, y, z } = -parent.position;
            let away = (step[2] * z + step[1] * y) + step[0] * x;
            (step.map(|side| through(columns, side)), through(columns, away) + at)
        });
        affine(Mat33 { columns }, at)
    }
}

#[cfg(test)]
mod tests {
    use std::f32::consts::FRAC_1_SQRT_2;

    use glam::Affine3A;
    use sf_physics::math::{Quat, Vec3, vec3};
    use sf_physics::unity::Local;

    use super::{AS_LARGE, Branch};

    fn at(position: Vec3) -> Local {
        Local { position, rotation: Quat::IDENTITY, scale: AS_LARGE }
    }

    fn turned(y: f32, w: f32, scale: f32) -> Local {
        let scale = vec3(scale, scale, scale);
        Local { position: Vec3::ZERO, rotation: Quat { x: -0.0, y, z: -0.0, w }, scale }
    }

    fn assert_is(matrix: Affine3A, in_the_game: [u32; 12]) {
        let without_a_sign_of_zero = |part: f32| (part + 0.0).to_bits();
        assert_eq!(matrix.to_cols_array().map(without_a_sign_of_zero), in_the_game);
    }

    #[test]
    fn a_name_on_the_canvas_of_the_game_has_the_matrices_of_the_game() {
        let canvas = Branch::default().holding(turned(-1.490_116_1e-8, 1.0, 1.0));
        let root_of_a_half = f32::from_bits(0x3f35_04f4);
        let canvas = canvas.holding(turned(root_of_a_half, root_of_a_half, 0.014_821_702));
        assert_is(
            canvas.local_from_world(),
            [0xb6ca_67e9, 0, 0x4286_eff2, 0, 0x4286_eff1, 0, 0xc286_eff2, 0, 0xb6ca_67e9, 0, 0, 0],
        );
        let sign = Local { scale: vec3(0.999_886_1, 0.999_885_14, 0.999_886_1), ..at(vec3(-960.5, 607.0, -549.0001)) };
        let name = canvas.holding(sign).holding(at(vec3(0.0, -60.327_362, 0.0)));
        let name = name.holding(at(vec3(289.0, -112.009_995, -0.000_244_168_45)));
        assert_is(
            name.world_from_local(),
            [
                0xb0b6_1bba,
                0,
                0xbc72_cfa6,
                0,
                0x3c72_cf95,
                0,
                0x3c72_cfa6,
                0,
                0xb0b6_1bba,
                0xc102_31a4,
                0x40ce_2adf,
                0x411f_4091,
            ],
        );
    }

    #[test]
    fn what_is_put_somewhere_stays_there_whatever_it_hangs_from() {
        let mut own =
            Branch::default().holding(turned(FRAC_1_SQRT_2, FRAC_1_SQRT_2, 2.0)).holding(at(vec3(1.0, 2.0, 3.0)));
        own.put_at(vec3(4.0, 5.0, 6.0));
        own.turn_to(Quat::IDENTITY);
        let world = own.world_from_local();
        assert!(world.translation.abs_diff_eq(glam::vec3a(4.0, 5.0, 6.0), 1e-5), "{world:?}");
        assert!(world.matrix3.abs_diff_eq(glam::Mat3A::from_diagonal(glam::Vec3::splat(2.0)), 1e-5), "{world:?}");
    }
}

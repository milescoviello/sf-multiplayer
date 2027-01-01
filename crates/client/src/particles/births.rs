use std::array;

use glam::Vec3;
use sf_maps::draw::{Shape, ShapeKind};
use sf_physics::unity::{TURNS_PER_RADIAN, reciprocal_root, wave};

use super::mix;
use super::random::{LANES, Lanes};

const WHOLE_TURN: f32 = std::f32::consts::TAU;
const CENTER: f32 = 0.005;
const HARDLY_LONG: f32 = 1e-5;

#[derive(Clone, Copy, Debug)]
pub struct Start {
    pub place: Vec3,
    pub toward: Vec3,
}

pub fn directed(way: Vec3) -> Option<Vec3> {
    let square = (way.x * way.x + way.y * way.y) + way.z * way.z;
    (square > HARDLY_LONG).then(|| way * reciprocal_root(square))
}

/// What has no direction goes along x in the engine, also a particle that is born close to the center of a sphere.
fn directed_or_aside(way: Vec3) -> Vec3 {
    directed(way).unwrap_or(Vec3::X)
}

fn around(radians: f32) -> [f32; 2] {
    let turns = radians * TURNS_PER_RADIAN;
    [wave(turns), wave(turns + -0.25)]
}

fn directions(random: &mut Lanes) -> [Vec3; LANES] {
    let (heights, turns) = (random.between(1.0, -1.0), random.between(WHOLE_TURN, 0.0));
    array::from_fn(|lane| {
        let (z, [x, y]) = (heights[lane], around(turns[lane]));
        let width = (1.0 - z * z).sqrt();
        Vec3::new(x * width, y * width, z)
    })
}

/// The engine takes the root of a volume with a logarithm and a power of its own.
fn third_root(value: f32) -> f32 {
    const MANTISSA: u32 = 0x007f_ffff;
    const BIAS: i32 = 127;
    let [slope, cubic, square] = [0x3fb8_0d57, 0x3e47_0bd9, 0xbf21_dda4].map(f32::from_bits);
    let [rise, bend] = [0x3f2e_a941, 0x3ea2_ad7f].map(f32::from_bits);
    let bits = value.to_bits();
    let octave = (bits.cast_signed() >> 23) as f32 - BIAS as f32;
    let part = f32::from_bits(bits & MANTISSA | 1.0_f32.to_bits()) - 1.0;
    let logarithm = (octave + slope * part) + (cubic * part + square) * (part * part);
    let power = (logarithm * (1.0 / 3.0)).max(-BIAS as f32);
    let whole = power.floor();
    let left = power - whole;
    let octave = f32::from_bits(((whole as i32 + BIAS) << 23).cast_unsigned());
    ((rise * left + 1.0) + (left * left) * bend) * octave
}

fn in_a_ball(random: &mut Lanes, only_surface: bool) -> [Vec3; LANES] {
    let surface = directions(random);
    if only_surface {
        return surface;
    }
    let volumes = random.between(1.0, CENTER);
    array::from_fn(|lane| surface[lane] * third_root(volumes[lane]))
}

fn in_a_box(random: &mut Lanes, sides: [f32; 3]) -> [Vec3; LANES] {
    let [x, y, z] = sides.map(|side| side * 0.5);
    let [z, y, x] = [z, y, x].map(|half| random.between(half, -half));
    array::from_fn(|lane| Vec3::new(x[lane], y[lane], z[lane]))
}

fn in_a_disc(random: &mut Lanes, radians: f32, only_edge: bool) -> [[f32; 2]; LANES] {
    let turns = random.between(radians, 0.0);
    let areas = if only_edge { [1.0; LANES] } else { random.between(1.0, CENTER) };
    array::from_fn(|lane| {
        let reach = areas[lane].sqrt();
        around(turns[lane]).map(|part| part * reach)
    })
}

fn radians(degrees: f32) -> f32 {
    degrees / 360.0 * 2.0 * std::f32::consts::PI
}

fn in_a_cone(random: &mut Lanes, shape: &Shape) -> [Start; LANES] {
    let places = in_a_disc(random, radians(shape.arc), shape.only_surface);
    let mut leans = places;
    if shape.random_direction > 0.0 {
        let others = in_a_disc(random, WHOLE_TURN, false);
        leans = array::from_fn(|lane| {
            array::from_fn(|axis| mix(places[lane][axis], others[lane][axis], shape.random_direction))
        });
    }
    let [along, aside] = around(radians(shape.angle));
    array::from_fn(|lane| {
        let ([x, y], [lean_x, lean_y]) = (places[lane], leans[lane]);
        let toward = Vec3::new(lean_x * aside, lean_y * aside, along);
        Start { place: Vec3::new(x * shape.radius, y * shape.radius, 0.0), toward }
    })
}

pub fn starts(shape: &Shape, random: &mut Lanes) -> [Start; LANES] {
    let starts = match shape.kind {
        ShapeKind::Sphere | ShapeKind::HalfSphere => in_a_ball(random, shape.only_surface).map(|point| {
            let place = point * shape.radius;
            let z = if shape.kind == ShapeKind::HalfSphere { place.z.abs() } else { place.z };
            Start { place: place.with_z(z), toward: place.with_z(z) }
        }),
        ShapeKind::Cone => in_a_cone(random, shape),
        ShapeKind::Box => in_a_box(random, shape.sides).map(|place| Start { place, toward: Vec3::Z }),
    };
    let mut starts = starts.map(|start| Start { toward: directed_or_aside(start.toward), ..start });
    if shape.random_direction > 0.0 && shape.kind != ShapeKind::Cone {
        let others = directions(random);
        for (start, other) in starts.iter_mut().zip(others) {
            start.toward = (other - start.toward) * shape.random_direction + start.toward;
        }
    }
    if shape.outward_direction > 0.0 {
        for start in &mut starts {
            let away = directed_or_aside(start.place);
            start.toward = (away - start.toward) * shape.outward_direction + start.toward;
        }
    }
    starts
}

#[cfg(test)]
mod tests {
    use sf_maps::draw::{Shape, ShapeKind};

    use super::super::random::Lanes;
    use super::starts;

    const SEED: u32 = 7;

    fn shape(kind: ShapeKind) -> Shape {
        Shape {
            kind,
            only_surface: false,
            angle: 25.0,
            length: 5.0,
            sides: [1.0, 2.0, 3.0],
            radius: 0.5,
            arc: 360.0,
            random_direction: 0.0,
            outward_direction: 0.0,
        }
    }

    fn assert_starts(name: &str, shape: &Shape, wanted: [[u32; 6]; 2]) {
        for (lane, (start, wanted)) in starts(shape, &mut Lanes::new(SEED)).iter().zip(wanted).enumerate() {
            let [x, y, z, directed @ ..] = wanted;
            assert_eq!(start.place.to_array().map(f32::to_bits), [x, y, z], "place of {name} {lane}: {}", start.place);
            let way = glam::Vec3::from_array(directed.map(f32::from_bits));
            assert!(start.toward.abs_diff_eq(way, 2.5e-7), "way of {name} {lane}: {} for {way}", start.toward);
        }
    }

    #[test]
    fn births_are_those_of_the_engine() {
        let ball = Shape { radius: 2.0, ..shape(ShapeKind::HalfSphere) };
        assert_starts(
            "a half ball",
            &ball,
            [
                [0xbf1d_0fac, 0x3f9a_cc00, 0x3cd9_8ecc, 0xbee7_98c4, 0x3f64_4200, 0x3ca0_66c2],
                [0x3e34_618f, 0x3fb0_6189, 0x3f9e_6c2d, 0x3dc1_e64a, 0x3f3d_9986, 0x3f2a_4b9e],
            ],
        );
        assert_starts(
            "its surface",
            &Shape { only_surface: true, ..ball },
            [
                [0xbf67_98c1, 0x3fe4_41fe, 0x3d20_66c0, 0xbee7_98c3, 0x3f64_4200, 0x3ca0_66c1],
                [0x3e41_e648, 0x3fbd_9984, 0x3faa_4b9c, 0x3dc1_e64a, 0x3f3d_9985, 0x3f2a_4b9d],
            ],
        );
        let cone = shape(ShapeKind::Cone);
        assert_starts(
            "a cone",
            &cone,
            [
                [0xbe92_5bd8, 0xbc90_3ad4, 0x0000_0000, 0xbe83_df96, 0xbc81_f483, 0x3f77_5459],
                [0x3df5_8360, 0x3e56_e040, 0x0000_0000, 0x3ddf_5dc9, 0x3e43_7e29, 0x3f79_bc4e],
            ],
        );
        assert_starts(
            "a spread cone",
            &Shape { random_direction: 0.5, ..cone },
            [
                [0xbe92_5bd8, 0xbc90_3ad4, 0x0000_0000, 0xbe43_d79f, 0x3e29_d2e7, 0x3f77_a96b],
                [0x3df5_8360, 0x3e56_e040, 0x0000_0000, 0x3dde_8034, 0xbd9d_d797, 0x3f7d_b7fe],
            ],
        );
        assert_starts(
            "the edge of half a cone",
            &Shape { only_surface: true, arc: 180.0, ..shape(ShapeKind::Cone) },
            [
                [0xbc7b_eb0c, 0x3eff_e102, 0x0000_0000, 0xbc54_ee2f, 0x3ed8_4739, 0x3f68_03ca],
                [0x3edd_6909, 0x3e80_8139, 0x0000_0000, 0x3ebb_24e2, 0x3e59_3bdf, 0x3f68_03cb],
            ],
        );
        assert_starts(
            "a box in all directions",
            &Shape { random_direction: 1.0, ..shape(ShapeKind::Box) },
            [
                [0xbe47_e78c, 0xbeb3_7c84, 0x3cf0_9a00, 0xbf6b_234d, 0x3e54_a7ff, 0x3eac_46a0],
                [0x3e98_309c, 0xbf0a_5c58, 0xbf7f_7169, 0xbf4e_24ad, 0x3f0b_2371, 0x3e72_b328],
            ],
        );
        assert_starts(
            "a box half outward",
            &Shape { outward_direction: 0.5, ..shape(ShapeKind::Box) },
            [
                [0xbe47_e78c, 0xbeb3_7c84, 0x3cf0_9a00, 0xbe78_6fd7, 0xbedf_0fcd, 0x3f09_581e],
                [0x3e98_309c, 0xbf0a_5c58, 0xbf7f_7169, 0x3e01_bc39, 0xbe6b_e49a, 0x3d98_fbe0],
            ],
        );
    }

    #[test]
    fn who_is_born_close_to_the_center_goes_along_x() {
        assert_starts(
            "a small ball",
            &Shape { radius: 0.004, ..shape(ShapeKind::Sphere) },
            [
                [0xbaa0_d4a8, 0x3b1e_8313, 0x385e_c77a, 0x3f80_0000, 0x0000_0000, 0x0000_0000],
                [0x39b8_b5d2, 0x3b34_9d39, 0xbb22_3987, 0x3dc1_e648, 0x3f3d_9985, 0xbf2a_4b9d],
            ],
        );
    }
}

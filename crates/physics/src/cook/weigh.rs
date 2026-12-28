use crate::hull::Hull;
use crate::math::{Mat33, Vec3, vec3};

const SEARCH_STEPS: u16 = 1024;

pub struct Weighed {
    pub mass: f32,
    pub center: Vec3,
    pub inertia: Mat33,
}

impl Weighed {
    pub fn of(hull: &Hull) -> Self {
        let mut middle = Vec3::ZERO;
        for corner in &hull.corners {
            middle += *corner;
        }
        middle *= 1.0 / hull.corners.len() as f32;
        let mut sums = Sums::default();
        for face in &hull.faces {
            for at in 1..face.corners.len() - 1 {
                let corners = [0, at, at + 1].map(|corner| hull.corners[face.corners[corner]] - middle);
                sums.add(corners.map(wide));
            }
        }
        sums.weighed(middle)
    }
}

#[derive(Default)]
struct Sums {
    volume: f64,
    first: [f64; 3],
    squares: [f64; 3],
    products: [f64; 3],
}

fn wide(v: Vec3) -> [f64; 3] {
    v.to_array().map(f64::from)
}

fn others(axis: usize) -> [usize; 2] {
    [(axis + 1) % 3, (axis + 2) % 3]
}

impl Sums {
    fn add(&mut self, [a, b, c]: [[f64; 3]; 3]) {
        for axis in 0..3 {
            let [y, z] = others(axis);
            let across = (b[y] - a[y]) * (c[z] - a[z]) - (b[z] - a[z]) * (c[y] - a[y]);
            let terms = Terms::of(a[axis], b[axis], c[axis]);
            if axis == 0 {
                self.volume += across * terms.linear;
            }
            self.first[axis] += across * terms.square;
            self.squares[axis] += across * terms.cube;
            let [p, q, r] = terms.weights;
            self.products[axis] += across * (a[y] * p + b[y] * q + c[y] * r);
        }
    }

    fn weighed(self, middle: Vec3) -> Weighed {
        let volume = self.volume * (1.0 / 6.0);
        let near = Vec3::from_array(self.first.map(|sum| (sum * (1.0 / 24.0) / volume) as f32));
        let squares = self.squares.map(|sum| sum * (1.0 / 60.0));
        let mut along = [0, 1, 2].map(|axis| squares[(axis + 1) % 3] + squares[(axis + 2) % 3]);
        let mut between = self.products.map(|sum| -(sum * (1.0 / 120.0)));
        let mut center = near;
        if middle != Vec3::ZERO {
            center = near + middle;
            let (from, to) = (near.to_array(), center.to_array());
            for axis in 0..3 {
                let [y, z] = others(axis);
                let squared = |v: [f32; 3]| v[y] * v[y] + v[z] * v[z];
                along[axis] -= volume * f64::from(squared(from) - squared(to));
                between[axis] += volume * f64::from(from[axis] * from[y] - to[axis] * to[y]);
            }
        }
        let sign = if volume < 0.0 { -1.0 } else { 1.0 };
        let [xx, yy, zz] = along.map(|part| sign * part as f32);
        let [xy, yz, zx] = between.map(|part| sign * part as f32);
        let columns = [[xx, xy, zx], [xy, yy, yz], [zx, yz, zz]].map(Vec3::from_array);
        Weighed { mass: volume.abs() as f32, center, inertia: Mat33 { columns } }
    }
}

struct Terms {
    linear: f64,
    square: f64,
    cube: f64,
    weights: [f64; 3],
}

impl Terms {
    fn of(a: f64, b: f64, c: f64) -> Self {
        let two = a + b;
        let linear = two + c;
        let squared = a * a;
        let of_two = squared + b * two;
        let square = of_two + c * linear;
        let cube = a * squared + b * of_two + c * square;
        Self { linear, square, cube, weights: [a, b, c].map(|w| square + w * (linear + w)) }
    }
}

pub fn inner_radius(hull: &Hull, center: Vec3) -> f32 {
    let depths = hull.faces.iter().map(|face| (face.normal.dot(center) + face.offset).abs());
    depths.fold(f32::MAX, f32::min)
}

pub fn inner_half(hull: &Hull, center: Vec3, size: Vec3, radius: f32) -> Vec3 {
    let is_inside = |corner: Vec3| hull.faces.iter().all(|face| corner.dot(face.normal) + face.offset <= 0.0);
    let fits = |half: Vec3| {
        (0..8_u8).all(|corner| {
            let side = |bit: u8, half: f32| if corner & bit == 0 { half } else { -half };
            is_inside(center + vec3(side(1, half.x), side(2, half.y), side(4, half.z)))
        })
    };
    let least = radius / 3.0_f32.sqrt();
    let long = longest(size);
    let half = |length: f32, width: f32| {
        let mut half = [width; 3];
        half[long] = length;
        Vec3::from_array(half)
    };
    let most = size.to_array()[long] * 0.5;
    let step = (most - least) / f32::from(SEARCH_STEPS);
    let shrinking = std::iter::successors(Some(most), |length| Some(length - step));
    let mut lengths = shrinking.take(usize::from(SEARCH_STEPS));
    let length = lengths.find(|length| fits(half(*length, least))).unwrap_or(least);

    let step = (radius - least) / f32::from(SEARCH_STEPS);
    let growing = std::iter::successors(Some(least), |width| Some(width + step));
    let widths = growing.skip(1).take(usize::from(SEARCH_STEPS)).take_while(|width| fits(half(length, *width)));
    half(length, widths.last().unwrap_or(least))
}

fn longest(size: Vec3) -> usize {
    let [x, y, z] = size.to_array();
    if z > x.max(y) { 2 } else { usize::from(y > x) }
}

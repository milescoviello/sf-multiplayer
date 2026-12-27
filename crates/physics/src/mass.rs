use std::f32::consts::PI;
use std::ops::Add;

use crate::capsule::Capsule;
use crate::math::{Mat33, Quat, Transform, Vec3, vec3};
use crate::scene::Form;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Balance {
    pub center: Transform,
    pub inertia: Vec3,
}

impl Balance {
    pub const WITHOUT_SHAPES: Self = Self { center: Transform::IDENTITY, inertia: vec3(1.0, 1.0, 1.0) };

    pub fn of(mass: f32, shapes: impl IntoIterator<Item = (Form, Transform)>) -> Self {
        let mut whole = Tensor::EMPTY;
        for (form, place) in shapes {
            whole = whole + Tensor::of(form).placed(&place);
        }
        if whole.mass <= 0.0 {
            return Self::WITHOUT_SHAPES;
        }
        whole = whole.scaled(mass / whole.mass);
        let center = whole.center;
        whole.shift(-center);
        let (inertia, rotation) = principal_axes(&whole.inertia);
        Self { center: Transform { rotation: rotation.normalized(), position: center }, inertia }
    }
}

#[derive(Clone, Copy)]
struct Tensor {
    inertia: Mat33,
    center: Vec3,
    mass: f32,
}

impl Tensor {
    const EMPTY: Self = Self { inertia: Mat33 { columns: [Vec3::ZERO; 3] }, center: Vec3::ZERO, mass: 0.0 };

    fn of(form: Form) -> Self {
        let (mass, inertia) = match form {
            Form::Box { half } => {
                let mass = 8.0 * half.x * half.y * half.z;
                let share = (1.0 / 3.0) * mass;
                let (x, y, z) = (half.x * half.x, half.y * half.y, half.z * half.z);
                (mass, vec3(y + z, z + x, x + y) * share)
            }
            Form::Sphere { radius } => {
                let mass = ball(radius);
                let inertia = mass * radius * radius * (2.0 / 5.0);
                (mass, vec3(inertia, inertia, inertia))
            }
            Form::Capsule(Capsule { radius: r, half_height: l }) => {
                let area = PI * r * r;
                let ends = r * r * r * (8.0 / 15.0);
                let along = area * (ends + l * r * r);
                let across =
                    area * (ends + l * r * r * (3.0 / 2.0) + l * l * r * (4.0 / 3.0) + l * l * l * (2.0 / 3.0));
                (ball(r) + area * (2.0 * l), vec3(along, across, across))
            }
        };
        Self { inertia: diagonal(inertia), center: Vec3::ZERO, mass }
    }

    fn placed(mut self, place: &Transform) -> Self {
        let turn = Mat33::from_quat(place.rotation);
        self.inertia = product(&product(&turn, &self.inertia), &transposed(&turn));
        self.center = turn.transform(self.center);
        self.shift(place.position);
        self
    }

    fn shift(&mut self, by: Vec3) {
        if by == Vec3::ZERO {
            return;
        }
        let (before, after) = (self.center, self.center + by);
        let mut change = product(&crossing(before), &crossing(before));
        if after != Vec3::ZERO {
            change = each(&change, &product(&crossing(after), &crossing(after)), |a, b| a - b);
        }
        self.inertia = each(&self.inertia, &change, |old, change| old + change * self.mass);
        self.center = after;
    }

    fn scaled(self, factor: f32) -> Self {
        let columns = self.inertia.columns.map(|column| column * factor);
        Self { inertia: Mat33 { columns }, center: self.center, mass: self.mass * factor }
    }
}

impl Add for Tensor {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        let mass = self.mass + other.mass;
        let center = (self.center * self.mass + other.center * other.mass) * (1.0 / mass);
        Self { inertia: each(&self.inertia, &other.inertia, |a, b| a + b), center, mass }
    }
}

fn ball(radius: f32) -> f32 {
    (4.0 / 3.0) * PI * radius * radius * radius
}

fn diagonal(v: Vec3) -> Mat33 {
    Mat33 { columns: [vec3(v.x, 0.0, 0.0), vec3(0.0, v.y, 0.0), vec3(0.0, 0.0, v.z)] }
}

fn crossing(v: Vec3) -> Mat33 {
    Mat33 { columns: [vec3(0.0, v.z, -v.y), vec3(-v.z, 0.0, v.x), vec3(v.y, -v.x, 0.0)] }
}

fn product(a: &Mat33, b: &Mat33) -> Mat33 {
    Mat33 { columns: b.columns.map(|column| a.transform(column)) }
}

fn transposed(m: &Mat33) -> Mat33 {
    let [a, b, c] = m.columns;
    Mat33 { columns: [vec3(a.x, b.x, c.x), vec3(a.y, b.y, c.y), vec3(a.z, b.z, c.z)] }
}

fn each(a: &Mat33, b: &Mat33, join: impl Fn(Vec3, Vec3) -> Vec3) -> Mat33 {
    let [x, y, z] = a.columns;
    let [p, q, r] = b.columns;
    Mat33 { columns: [join(x, p), join(y, q), join(z, r)] }
}

fn principal_axes(inertia: &Mat33) -> (Vec3, Quat) {
    const MOST_ROUNDS: usize = 24;
    let mut found = Quat::IDENTITY;
    let mut turned = *inertia;
    for _ in 0..MOST_ROUNDS {
        let axes = Mat33::from_quat(found);
        turned = product(&product(&transposed(&axes), inertia), &axes);
        let [x, y, z] = turned.columns.map(|column| [column.x, column.y, column.z]);
        let (yz, xz, xy) = (y[2].abs(), x[2].abs(), x[1].abs());
        let (axis, [first, second, between]) = if yz > xz && yz > xy {
            (0, [y[1], z[2], y[2]])
        } else if xz > xy {
            (1, [z[2], x[0], z[0]])
        } else {
            (2, [x[0], y[1], x[1]])
        };
        if between == 0.0 || (first - second).abs() > 2e6 * (2.0 * between).abs() {
            break;
        }
        found = (found * quarter_step(axis, (first - second) / (2.0 * between))).normalized();
    }
    let [x, y, z] = turned.columns;
    (vec3(x.x, y.y, z.z), found)
}

fn quarter_step(axis: usize, cotangent_of_double: f32) -> Quat {
    const NEARLY_STRAIGHT: f32 = 1000.0;
    let (w, steep) = (cotangent_of_double, cotangent_of_double.abs());
    let (sine, cosine) = if steep > NEARLY_STRAIGHT {
        (1.0 / (4.0 * w), 1.0)
    } else {
        let tangent = 1.0 / (steep + (w * w + 1.0).sqrt());
        let cosine = 1.0 / (tangent * tangent + 1.0).sqrt();
        let sign = if w < 0.0 { -1.0 } else { 1.0 };
        (((1.0 - cosine) * 0.5).sqrt() * sign, f32::midpoint(1.0, cosine).sqrt())
    };
    let mut parts = [0.0; 3];
    parts[axis] = sine;
    Quat { x: parts[0], y: parts[1], z: parts[2], w: cosine }
}

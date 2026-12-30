use crate::bounds::Bounds;
use crate::math::{Mat33, Transform, Vec3, vec3};
use crate::population::ShapeId;
use crate::scene::{BodyId, Form, Scene, Shape};

#[derive(Clone, Copy, Debug)]
pub struct Zone {
    pub body: Option<BodyId>,
    pub place: Transform,
    pub half: Vec3,
    pub layer: u8,
}

struct Boxed {
    place: Transform,
    half: Vec3,
}

impl Boxed {
    fn distance(&self, point: Vec3) -> f32 {
        let local = self.place.rotation.rotate_inverse(point - self.place.position);
        let [x, y, z] = local.to_array();
        let half = self.half;
        (local - vec3(x.clamp(-half.x, half.x), y.clamp(-half.y, half.y), z.clamp(-half.z, half.z))).magnitude()
    }

    fn overlaps_box(&self, place: &Transform, half: Vec3) -> bool {
        let (own, other) = (Mat33::from_quat(self.place.rotation).columns, Mat33::from_quat(place.rotation).columns);
        let away = place.position - self.place.position;
        let crossed = own.iter().flat_map(|one| other.iter().map(|two| one.cross(*two)));
        let axes = own.into_iter().chain(other).chain(crossed);
        axes.filter(|axis| axis.magnitude_squared() > 1e-8).all(|axis| {
            let reach = |[x, y, z]: [Vec3; 3], half: Vec3| {
                (x.dot(axis) * half.x).abs() + (y.dot(axis) * half.y).abs() + (z.dot(axis) * half.z).abs()
            };
            away.dot(axis).abs() <= reach(own, self.half) + reach(other, half)
        })
    }

    fn overlaps(&self, form: &Form, place: &Transform) -> bool {
        const ROUNDS: usize = 40;
        match form {
            Form::Box { half } => self.overlaps_box(place, *half),
            Form::Sphere { radius } => self.distance(place.position) <= *radius,
            Form::Hull(solid) => solid.meets_box(place, self.half, &self.place),
            Form::Capsule(capsule) => {
                let along = place.rotation.rotate(vec3(capsule.half_height, 0.0, 0.0));
                let at = |share: f32| self.distance(place.position + along * share);
                let (mut low, mut high) = (-1.0_f32, 1.0_f32);
                for _ in 0..ROUNDS {
                    let third = (high - low) / 3.0;
                    if at(low + third) < at(high - third) { high -= third } else { low += third }
                }
                at(f32::midpoint(low, high)) <= capsule.radius
            }
        }
    }
}

impl Scene {
    /// Unity tells what stays in a trigger by the address of each shape, and those of a player lie as they were made.
    pub fn shapes_inside(&self, zone: &Zone) -> Vec<ShapeId> {
        let boxed = Boxed { place: self.place_of_the_zone(zone), half: zone.half };
        let meets = |shape: &Shape| {
            let is_another = shape.body.is_some() && shape.body != zone.body && !shape.is_trigger;
            is_another && self.do_layers_meet(zone.layer, shape.layer)
        };
        let met = self.shapes.iter().enumerate().filter(|(_, shape)| meets(shape));
        let inside = met.filter(|(_, shape)| boxed.overlaps(&shape.form, &self.pose_of(shape)));
        let mut inside: Vec<ShapeId> = inside.map(|(id, _)| id).collect();
        inside.sort_unstable_by_key(|id| self.shapes_made_as[*id]);
        inside
    }

    /// The game reports what is inside a trigger at the start of a step, unless the bounds have parted by its end.
    pub fn still_meets(&self, zone: &Zone, shape: ShapeId) -> bool {
        let (offset, shape) = (self.settings.contact_offset, &self.shapes[shape]);
        let bounds = Bounds::of_box(&self.place_of_the_zone(zone), zone.half, offset);
        bounds.meets(&shape.form.bounds(&self.pose_of(shape), offset))
    }

    fn place_of_the_zone(&self, zone: &Zone) -> Transform {
        zone.body.map_or(zone.place, |body| self.bodies[body].pose().child(&zone.place))
    }
}

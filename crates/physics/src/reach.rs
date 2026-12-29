use crate::body::Body;
use crate::bounds::Bounds;
use crate::math::Transform;
use crate::population::ShapeId;
use crate::scene::{BodyId, Shape};

type Bits = [u32; 7];

#[derive(Clone, Copy, Debug)]
struct Known {
    center_to_world: Bits,
    center_in_body: Bits,
    pose: Transform,
    has_moved: bool,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Reach {
    bodies: Vec<Known>,
    places: Vec<Option<(Option<BodyId>, Bits)>>,
    poses: Vec<Transform>,
    bounds: Vec<Bounds>,
}

fn bits(Transform { rotation: r, position: p }: &Transform) -> Bits {
    [r.x, r.y, r.z, r.w, p.x, p.y, p.z].map(f32::to_bits)
}

impl Known {
    fn of(body: &Body) -> Self {
        Self {
            center_to_world: bits(&body.center_to_world),
            center_in_body: bits(&body.center_in_body),
            pose: body.pose(),
            has_moved: true,
        }
    }

    fn follow(&mut self, body: &Body) {
        self.has_moved =
            self.center_to_world != bits(&body.center_to_world) || self.center_in_body != bits(&body.center_in_body);
        if self.has_moved {
            *self = Self::of(body);
        }
    }
}

impl Reach {
    pub(crate) fn follow(&mut self, bodies: &[Body], shapes: &[Shape], contact_offset: f32) -> bool {
        let mut has_changed = false;
        self.bodies.truncate(bodies.len());
        for (known, body) in self.bodies.iter_mut().zip(bodies) {
            known.follow(body);
        }
        self.bodies.extend(bodies[self.bodies.len()..].iter().map(Known::of));
        self.places.resize(shapes.len(), None);
        self.poses.resize(shapes.len(), Transform::IDENTITY);
        self.bounds.resize(shapes.len(), Bounds { low: [0; 3], high: [0; 3] });
        for (id, shape) in shapes.iter().enumerate() {
            let body = shape.body.map(|body| &self.bodies[body]);
            let place = Some((shape.body, bits(&shape.place)));
            if self.places[id] == place && body.is_none_or(|body| !body.has_moved) {
                continue;
            }
            has_changed = true;
            self.places[id] = place;
            self.poses[id] = body.map_or(shape.place, |body| body.pose.child(&shape.place));
            self.bounds[id] = shape.form.bounds(&self.poses[id], contact_offset);
        }
        has_changed
    }

    pub(crate) fn poses(&self) -> &[Transform] {
        &self.poses
    }

    pub(crate) fn bounds(&self) -> &[Bounds] {
        &self.bounds
    }

    pub(crate) fn forget(&mut self, shape: ShapeId) {
        if let Some(place) = self.places.get_mut(shape) {
            *place = None;
        }
    }
}

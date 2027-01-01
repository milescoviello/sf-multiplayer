use std::collections::BTreeSet;

use crate::body::Body;
use crate::bounds::Bounds;
use crate::math::Transform;
use crate::population::ShapeId;
use crate::scene::{BodyId, Shape};
use crate::sse;

type Bits = [u32; 7];

#[derive(Clone, Copy, Debug)]
struct Known {
    center_to_world: Bits,
    center_in_body: Bits,
    pose: Transform,
    pose_for_the_sweep: Transform,
    has_moved: bool,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Reach {
    bodies: Vec<Known>,
    places: Vec<Option<(Option<BodyId>, Bits)>>,
    poses: Vec<Transform>,
    bounds: Vec<Bounds>,
    pub(crate) continuous: BTreeSet<BodyId>,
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
            pose_for_the_sweep: sse::child(&body.center_to_world, &sse::inverse(&body.center_in_body)),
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
        self.see_who_moved(bodies);
        self.places.resize(shapes.len(), None);
        self.poses.resize(shapes.len(), Transform::IDENTITY);
        self.bounds.resize(shapes.len(), Bounds { low: [0; 3], high: [0; 3] });
        let mut has_changed = false;
        for (id, shape) in shapes.iter().enumerate() {
            let has_moved = shape.body.is_some_and(|body| self.bodies[body].has_moved);
            if has_moved || self.places[id] != Some((shape.body, bits(&shape.place))) {
                self.place(id, shape, contact_offset);
                has_changed = true;
            }
        }
        has_changed
    }

    /// No script runs within a step, so what stands still in the world and on its body stays there. To catch
    /// what flies through a wall, the engine then looks around the whole way of a body with continuous collision.
    pub(crate) fn follow_the_bodies(
        &mut self,
        bodies: &[Body],
        (shapes, shapes_of_bodies): (&[Shape], &[Vec<ShapeId>]),
        contact_offset: f32,
    ) -> bool {
        self.see_who_moved(bodies);
        let mut has_changed = false;
        for (body, own) in shapes_of_bodies.iter().enumerate() {
            if self.bodies[body].has_moved {
                for id in own {
                    let before = self.bounds[*id];
                    self.place(*id, &shapes[*id], contact_offset);
                    if self.continuous.contains(&body) {
                        self.bounds[*id] = self.bounds[*id].and(&before);
                        self.forget(*id);
                    }
                }
                has_changed |= !own.is_empty();
            }
        }
        has_changed
    }

    fn see_who_moved(&mut self, bodies: &[Body]) {
        self.bodies.truncate(bodies.len());
        for (known, body) in self.bodies.iter_mut().zip(bodies) {
            known.follow(body);
        }
        self.bodies.extend(bodies[self.bodies.len()..].iter().map(Known::of));
    }

    fn place(&mut self, id: ShapeId, shape: &Shape, contact_offset: f32) {
        self.places[id] = Some((shape.body, bits(&shape.place)));
        self.poses[id] = shape.body.map_or(shape.place, |body| self.bodies[body].pose.child(&shape.place));
        let seen = shape.body.map(|body| sse::child(&self.bodies[body].pose_for_the_sweep, &shape.place));
        self.bounds[id] = shape.form.bounds(&seen.unwrap_or(shape.place), contact_offset);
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

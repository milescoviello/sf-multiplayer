use crate::body::Push;
use crate::math::{Vec3, vec3};
use crate::scene::{BodyId, Scene};

const UP: Vec3 = Vec3 { x: 0.0, y: 1.0, z: 0.0 };

#[derive(Clone, Copy)]
pub struct BlastCenter {
    pub at: Vec3,
    pub radius: f32,
    pub from_below: f32,
}

impl Scene {
    /// Unity takes the strength from where the blast is, and pushes as if it came from a little below.
    pub fn push_away(&mut self, body: BodyId, center: &BlastCenter, force: f32, push: Push) {
        const TOO_NEAR: f32 = 1e-5;
        let BlastCenter { at, radius, from_below } = *center;
        if self.bodies[body].is_kinematic {
            return;
        }
        let (_, squared) = self.nearest_in_bounds(body, at);
        let share = if radius > TOO_NEAR { 1.0 - (squared.sqrt() / radius).clamp(0.0, 1.0) } else { 1.0 };
        let below = vec3(at.x, at.y - from_below, at.z);
        let (nearest, _) = self.nearest_in_bounds(body, below);
        let own = &mut self.bodies[body];
        let away = nearest - below;
        let length = away.magnitude();
        let toward = if length > TOO_NEAR {
            away.map(|part| part / length)
        } else {
            let away = own.pose().point(own.center_in_body.position) - below;
            if away.magnitude() > TOO_NEAR { away } else { UP }
        };
        own.shove_at(toward * (share * force), nearest, push);
    }

    fn nearest_in_bounds(&self, body: BodyId, from: Vec3) -> (Vec3, f32) {
        let pose = self.bodies[body].pose();
        let mut nearest = None;
        let shapes = self.shapes_of(body).into_iter().map(|shape| &self.shapes[shape]);
        for shape in shapes.filter(|shape| !shape.is_trigger) {
            let (center, half) = shape.form.middle_and_half(&pose.child(&shape.place));
            let clamped = |away: f32, half: f32| if away < -half { -half } else { away.min(half) };
            let away = from - center;
            let within = vec3(clamped(away.x, half.x), clamped(away.y, half.y), clamped(away.z, half.z));
            let squared = (away - within).magnitude_squared();
            if nearest.is_none_or(|(_, before)| squared < before) {
                nearest = Some((if squared == 0.0 { from } else { center + within }, squared));
            }
        }
        nearest.unwrap_or_else(|| {
            let center = pose.point(self.bodies[body].center_in_body.position);
            (center, (from - center).magnitude_squared())
        })
    }
}

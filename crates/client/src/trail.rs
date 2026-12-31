use std::collections::VecDeque;

use glam::{Vec2, Vec3};
use sf_maps::draw::TrailLook;
use sf_maps::evaluate;

use crate::figure::Outline;
use crate::line::Line;

struct Place {
    at: Vec2,
    age: f32,
}

pub struct Trail {
    look: TrailLook,
    head: Vec2,
    newest: Vec2,
    behind: VecDeque<Place>,
    is_new: bool,
}

fn flat(at: Vec3) -> Vec2 {
    Vec2::new(at.z, at.y)
}

impl Trail {
    pub fn new(look: TrailLook, at: Vec3) -> Self {
        let head = flat(at);
        Self { look, head, newest: head, behind: VecDeque::from([Place { at: head, age: 0.0 }]), is_new: true }
    }

    /// The engine lets a trail grow old only from the frame after the one in which it was made.
    pub fn step(&mut self, seconds: f32, at: Vec3) {
        self.head = flat(at);
        if std::mem::take(&mut self.is_new) {
            return;
        }
        for place in &mut self.behind {
            place.age += seconds;
        }
        while self.behind.get(1).or(self.behind.front()).is_some_and(|next| next.age >= self.look.seconds) {
            self.behind.pop_front();
        }
        if self.newest.distance(self.head) >= self.look.least_step {
            self.newest = self.head;
            self.behind.push_back(Place { at: self.head, age: 0.0 });
        }
    }

    pub fn material(&self) -> Option<usize> {
        self.look.material.filter(|_| self.look.enabled)
    }

    fn points(&self) -> Vec<Vec2> {
        let mut points = vec![self.head];
        points.extend(self.behind.iter().skip(1).rev().map(|place| place.at).filter(|at| *at != self.head));
        if let Some(oldest) = self.behind.front() {
            let next = self.behind.get(1).map_or((self.head, 0.0), |next| (next.at, next.age));
            let left = (self.look.seconds - next.1) / (oldest.age - next.1).max(f32::EPSILON);
            points.push(next.0.lerp(oldest.at, left.clamp(0.0, 1.0)));
        }
        points
    }

    pub fn outline(&self) -> Outline {
        let TrailLook { width, width_along, corner_vertices, cap_vertices, .. } = &self.look;
        let points = self.points();
        if points.windows(2).all(|pair| pair[0] == pair[1]) {
            return Outline::default();
        }
        let line = Line { points: &points, corner_vertices: *corner_vertices, cap_vertices: *cap_vertices };
        line.outline(|way| width * evaluate(width_along, way) / 2.0)
    }
}

#[cfg(test)]
mod tests {
    use glam::{Vec2, Vec3};
    use sf_maps::draw::{Gradient, TrailLook};
    use sf_maps::{Curve, Key};

    use super::Trail;

    fn look() -> TrailLook {
        TrailLook {
            enabled: true,
            material: Some(0),
            seconds: 0.05,
            width: 0.2,
            width_along: Curve { keys: vec![Key { time: 0.0, value: 1.0, slope_in: 0.0, slope_out: 0.0 }] },
            color_along: Gradient::default(),
            corner_vertices: 0,
            cap_vertices: 0,
            least_step: 0.1,
            layer: 0,
            order: 0,
        }
    }

    #[test]
    fn a_trail_reaches_back_as_far_as_the_bullet_flew_in_its_time() {
        let mut trail = Trail::new(look(), Vec3::ZERO);
        trail.step(0.01, Vec3::ZERO);
        for step in 1..=30_u8 {
            trail.step(0.01, Vec3::Z * f32::from(step));
        }
        let points = trail.points();
        assert_eq!(points[0], Vec2::X * 30.0);
        assert!(points[points.len() - 1].distance(Vec2::X * 25.0) < 1e-3, "{points:?}");
        for _ in 0..6 {
            trail.step(0.01, Vec3::Z * 30.0);
        }
        assert!(trail.outline().corners.is_empty(), "a bullet that stopped has none");
    }

    #[test]
    fn a_trail_begins_at_the_muzzle_and_is_gone_when_its_bullet_has_stopped_between_two_places() {
        const FRAME: f32 = 1.0 / 60.0;
        let mut trail = Trail::new(look(), Vec3::ZERO);
        trail.step(FRAME, Vec3::ZERO);
        (1..=3_u8).for_each(|step| trail.step(FRAME, Vec3::Z * f32::from(step)));
        let points = trail.points();
        assert!(points[points.len() - 1].length() < 1e-3, "{points:?}");
        (0..30).for_each(|_| trail.step(FRAME, Vec3::Z * 3.05));
        assert_eq!(trail.points(), [Vec2::X * 3.05]);
        assert!(trail.outline().corners.is_empty());
    }
}

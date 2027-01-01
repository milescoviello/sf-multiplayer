use std::collections::VecDeque;

use glam::Vec3;
use sf_maps::draw::TrailLook;
use sf_maps::evaluate;

use crate::figure::Outline;
use crate::line::Line;

struct Place {
    at: Vec3,
    since: f32,
}

pub struct Trail {
    look: TrailLook,
    head: Option<Vec3>,
    behind: VecDeque<Place>,
}

impl Trail {
    pub fn new(look: TrailLook) -> Self {
        Self { look, head: None, behind: VecDeque::new() }
    }

    pub fn add_point(&mut self, at: Vec3, now: f32) {
        let has_moved = self.head.replace(at) != Some(at);
        let least = self.look.least_step * self.look.least_step;
        if has_moved && self.behind.back().is_none_or(|newest| newest.at.distance_squared(at) > least) {
            self.behind.push_back(Place { at, since: now });
        }
        while self.behind.front().is_some_and(|oldest| now > self.look.seconds + oldest.since) {
            self.behind.pop_front();
        }
    }

    pub fn material(&self) -> Option<usize> {
        self.look.material.filter(|_| self.look.enabled)
    }

    fn points(&self) -> Vec<Vec3> {
        let places = self.behind.iter().rev().map(|place| place.at);
        self.head.filter(|_| !self.behind.is_empty()).into_iter().chain(places).collect()
    }

    pub fn outline(&self) -> Outline {
        let TrailLook { width, width_along, corner_vertices, cap_vertices, .. } = &self.look;
        let line = Line { points: &self.points(), corner_vertices: *corner_vertices, cap_vertices: *cap_vertices };
        line.outline(|way| width * evaluate(width_along, way) / 2.0)
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;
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

    const FRAME: f32 = 0.02;

    fn points_of(trail: &Trail) -> Vec<f32> {
        trail.points().iter().map(|point| point.z).collect()
    }

    #[test]
    fn a_trail_goes_through_the_places_of_its_time_and_drops_them_whole() {
        let mut trail = Trail::new(look());
        for frame in 0..=6_u8 {
            trail.add_point(Vec3::Z * f32::from(frame), f32::from(frame) * FRAME);
        }
        assert_eq!(points_of(&trail), [6.0, 6.0, 5.0, 4.0]);
        trail.add_point(Vec3::Z * 6.05, 6.3 * FRAME);
        assert_eq!(points_of(&trail), [6.05, 6.0, 5.0, 4.0], "a step that is too short leaves no place");
        trail.add_point(Vec3::Z * 6.05, 7.3 * FRAME);
        assert_eq!(points_of(&trail), [6.05, 6.0, 5.0]);
    }

    #[test]
    fn a_trail_that_lost_every_place_comes_back_when_its_bullet_moves() {
        let mut trail = Trail::new(look());
        trail.add_point(Vec3::Z, 1.0);
        trail.add_point(Vec3::Z, 2.0);
        assert_eq!(points_of(&trail), [0.0; 0]);
        assert_eq!(trail.outline().corners, []);
        trail.add_point(Vec3::Z, 2.1);
        assert_eq!(points_of(&trail), [0.0; 0]);
        trail.add_point(Vec3::Z * 1.01, 2.2);
        assert_eq!(points_of(&trail), [1.01, 1.01]);
    }
    #[test]
    fn the_way_from_the_muzzle_into_the_plane_of_the_fight_is_a_part_of_the_trail() {
        let mut trail = Trail::new(look());
        trail.add_point(Vec3::X * 0.5, 0.0);
        trail.add_point(Vec3::ZERO, 0.0);
        trail.add_point(Vec3::Z, FRAME);
        assert_eq!(trail.points(), [Vec3::Z, Vec3::Z, Vec3::ZERO, Vec3::X * 0.5]);
    }
}

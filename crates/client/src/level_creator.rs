use glam::{Vec2, Vec3};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapAxis {
    Both,
    XAxis,
    YAxis,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapType {
    Corner,
    Face,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Vector2Pair {
    pub vec_a: Vec2,
    pub vec_b: Vec2,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnapPosition {
    corner_point: Vec3,
    face: Vector2Pair,
    difference: Vec3,
    axis: SnapAxis,
    snap_type: SnapType,
}

impl SnapPosition {
    pub fn new(point: Vec3) -> Self {
        Self::with_axis(point, SnapAxis::Both)
    }

    pub fn with_axis(point: Vec3, axis: SnapAxis) -> Self {
        Self {
            corner_point: point,
            face: Vector2Pair::default(),
            difference: Vec3::ZERO,
            axis,
            snap_type: SnapType::Corner,
        }
    }

    pub fn on_face(face: Vector2Pair, point: Vec3, axis: SnapAxis) -> Self {
        Self { corner_point: point, face, difference: Vec3::ZERO, axis, snap_type: SnapType::Face }
    }

    pub fn point(&self) -> Vec3 {
        self.corner_point
    }

    pub fn axis(&self) -> SnapAxis {
        self.axis
    }

    pub fn snap_type(&self) -> SnapType {
        self.snap_type
    }

    pub fn set_new_diff(&mut self, diff: Vec3) {
        self.difference = match self.axis {
            SnapAxis::XAxis => Vec3::new(0.0, diff.y, 0.0),
            SnapAxis::YAxis => Vec3::new(0.0, 0.0, diff.z),
            SnapAxis::Both => Vec3::ZERO,
        };
    }

    pub fn set_new_point(&mut self, point: Vec3) {
        self.corner_point = point;
    }

    pub fn has_reached_threshold(&mut self, mouse_pos: Vec3, threshold: f32) -> bool {
        let vector = if self.snap_type == SnapType::Face { self.new_face_snap_point(mouse_pos) } else { self.point() };
        self.corner_point = vector;
        let delta = mouse_pos - vector;
        if self.snap_type == SnapType::Face {
            delta.length() > threshold * 2.0
        } else {
            match self.axis {
                SnapAxis::Both => delta.length() > threshold,
                SnapAxis::XAxis => delta.z.abs() > threshold,
                SnapAxis::YAxis => delta.y.abs() > threshold,
            }
        }
    }

    fn new_face_snap_point(&self, mouse_pos: Vec3) -> Vec3 {
        let mut zero = Vec3::ZERO;
        match self.axis {
            SnapAxis::XAxis => {
                zero.z = mouse_pos
                    .z
                    .clamp(self.face.vec_a.x.min(self.face.vec_b.x), self.face.vec_a.x.max(self.face.vec_b.x));
                zero.y = self.face.vec_a.y;
            }
            SnapAxis::YAxis => {
                zero.y = mouse_pos
                    .y
                    .clamp(self.face.vec_a.y.min(self.face.vec_b.y), self.face.vec_a.y.max(self.face.vec_b.y));
                zero.z = self.face.vec_a.x;
            }
            SnapAxis::Both => panic!("Cannot have both as snapAxis On Face!"),
        }
        zero + self.difference
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn corner_thresholds_use_the_selected_axis() {
        let mut both = SnapPosition::new(Vec3::ZERO);
        assert!(!both.has_reached_threshold(Vec3::new(0.5, 0.0, 0.0), 1.0));
        assert!(both.has_reached_threshold(Vec3::new(2.0, 0.0, 0.0), 1.0));

        let mut x = SnapPosition::with_axis(Vec3::ZERO, SnapAxis::XAxis);
        assert!(!x.has_reached_threshold(Vec3::new(10.0, 0.0, 0.5), 1.0));
        assert!(x.has_reached_threshold(Vec3::new(0.0, 0.0, 2.0), 1.0));

        let mut y = SnapPosition::with_axis(Vec3::ZERO, SnapAxis::YAxis);
        assert!(!y.has_reached_threshold(Vec3::new(0.0, 0.5, 10.0), 1.0));
        assert!(y.has_reached_threshold(Vec3::new(0.0, 2.0, 0.0), 1.0));
    }

    #[test]
    fn face_snap_clamps_and_applies_the_difference() {
        let face = Vector2Pair { vec_a: Vec2::new(0.0, 1.0), vec_b: Vec2::new(10.0, 5.0) };
        let mut snap = SnapPosition::on_face(face, Vec3::ZERO, SnapAxis::XAxis);
        snap.set_new_diff(Vec3::new(9.0, 2.0, 3.0));
        assert!(snap.has_reached_threshold(Vec3::new(20.0, 7.0, 20.0), 1.0));
        assert_eq!(snap.point(), Vec3::new(0.0, 3.0, 10.0));

        let face = Vector2Pair { vec_a: Vec2::new(2.0, 3.0), vec_b: Vec2::new(8.0, 9.0) };
        let mut snap = SnapPosition::on_face(face, Vec3::ZERO, SnapAxis::YAxis);
        assert!(snap.has_reached_threshold(Vec3::new(0.0, 100.0, 0.0), 1.0));
        assert_eq!(snap.point(), Vec3::new(0.0, 9.0, 2.0));
    }

    #[test]
    #[should_panic(expected = "Cannot have both as snapAxis On Face!")]
    fn face_rejects_the_both_axis() {
        let face = Vector2Pair { vec_a: Vec2::ZERO, vec_b: Vec2::ONE };
        let mut snap = SnapPosition::on_face(face, Vec3::ZERO, SnapAxis::Both);
        let _ = snap.has_reached_threshold(Vec3::ZERO, 1.0);
    }
}

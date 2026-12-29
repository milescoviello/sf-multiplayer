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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapMask {
    None,
    Drag,
    Corner,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnapCorner {
    point: Vec2,
    mask: SnapMask,
}

impl SnapCorner {
    pub fn new(point: Vec2, mask: SnapMask) -> Self {
        Self { point, mask }
    }

    pub fn with_point(point: Vec2) -> Self {
        Self::new(point, SnapMask::None)
    }

    pub fn point(&self) -> Vec2 {
        self.point
    }

    pub fn mask(&self) -> SnapMask {
        self.mask
    }

    pub fn x(&self) -> f32 {
        self.point.x
    }

    pub fn y(&self) -> f32 {
        self.point.y
    }

    pub fn set_point(&mut self, point: Vec2) {
        self.point = point;
    }

    pub fn set_mask(&mut self, mask: SnapMask) {
        self.mask = mask;
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnapFace {
    face: Vector2Pair,
    mask: SnapMask,
}

impl SnapFace {
    pub fn new(face: Vector2Pair, mask: SnapMask) -> Self {
        Self { face, mask }
    }

    pub fn with_face(face: Vector2Pair) -> Self {
        Self::new(face, SnapMask::None)
    }

    pub fn face(&self) -> Vector2Pair {
        self.face
    }

    pub fn mask(&self) -> SnapMask {
        self.mask
    }

    pub fn vec_a(&self) -> Vec2 {
        self.face.vec_a
    }

    pub fn vec_b(&self) -> Vec2 {
        self.face.vec_b
    }

    pub fn set_face(&mut self, face: Vector2Pair) {
        self.face = face;
    }

    pub fn set_mask(&mut self, mask: SnapMask) {
        self.mask = mask;
    }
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

    pub fn copy(other: &Self) -> Self {
        *other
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

    pub fn set_axis(&mut self, axis: SnapAxis) {
        self.axis = axis;
    }

    pub fn set_type(&mut self, snap_type: SnapType) {
        self.snap_type = snap_type;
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
    fn snap_corner_and_face_accessors_match_the_game() {
        let mut corner = SnapCorner::with_point(Vec2::new(1.0, 2.0));
        assert_eq!(corner.point(), Vec2::new(1.0, 2.0));
        assert_eq!(corner.x(), 1.0);
        assert_eq!(corner.y(), 2.0);
        assert_eq!(corner.mask(), SnapMask::None);
        corner.set_point(Vec2::new(3.0, 4.0));
        corner.set_mask(SnapMask::Drag);
        assert_eq!(corner.point(), Vec2::new(3.0, 4.0));
        assert_eq!(corner.mask(), SnapMask::Drag);

        let face = Vector2Pair { vec_a: Vec2::new(1.0, 2.0), vec_b: Vec2::new(3.0, 4.0) };
        let mut snap_face = SnapFace::with_face(face);
        assert_eq!(snap_face.face(), face);
        assert_eq!(snap_face.vec_a(), face.vec_a);
        assert_eq!(snap_face.vec_b(), face.vec_b);
        assert_eq!(snap_face.mask(), SnapMask::None);
        let other = Vector2Pair { vec_a: Vec2::new(5.0, 6.0), vec_b: Vec2::new(7.0, 8.0) };
        snap_face.set_face(other);
        snap_face.set_mask(SnapMask::Corner);
        assert_eq!(snap_face.face(), other);
        assert_eq!(snap_face.mask(), SnapMask::Corner);
    }

    #[test]
    fn snap_position_copy_and_property_setters_match_the_game() {
        let face = Vector2Pair { vec_a: Vec2::new(1.0, 2.0), vec_b: Vec2::new(3.0, 4.0) };
        let mut snap = SnapPosition::on_face(face, Vec3::new(1.0, 2.0, 3.0), SnapAxis::XAxis);
        snap.set_new_diff(Vec3::new(4.0, 5.0, 6.0));
        snap.set_axis(SnapAxis::YAxis);
        snap.set_type(SnapType::Corner);
        let copied = SnapPosition::copy(&snap);
        assert_eq!(copied, snap);
        assert_eq!(copied.axis(), SnapAxis::YAxis);
        assert_eq!(copied.snap_type(), SnapType::Corner);
        snap.set_new_point(Vec3::ZERO);
        assert_eq!(copied.point(), Vec3::new(1.0, 2.0, 3.0));
    }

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

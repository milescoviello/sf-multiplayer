use sf_physics::math::{Vec3, vec3};
use sf_physics::script::{clamp, length};

use super::{LevelCreator, SNAP_CONNECT_THRESHOLD};
use crate::error::EditorError;
use crate::frame::Frame;
use crate::input::Input;
use crate::level_tools_handler::ToolState;
use crate::scene::Scene;

pub type Flat = [f32; 2];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapType {
    Corner,
    Face,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapAxis {
    Both,
    XAxis,
    YAxis,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapMask {
    None,
    Drag,
    Corner,
}

#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Vector2Pair {
    pub vec_a: Flat,
    pub vec_b: Flat,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnapCorner {
    pub point: Flat,
    pub mask: SnapMask,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnapFace {
    pub face: Vector2Pair,
    pub mask: SnapMask,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SnapPosition {
    pub point: Vec3,
    pub axis: SnapAxis,
    pub kind: SnapType,
    face: Vector2Pair,
    difference: Vec3,
}

pub(super) fn flat_length([x, y]: Flat) -> f32 {
    let [x, y] = [x, y].map(f64::from);
    ((x * x + y * y) as f32).sqrt()
}

pub(super) fn minus([ax, ay]: Flat, [bx, by]: Flat) -> Flat {
    [ax - bx, ay - by]
}

pub(super) fn are_nearly_the_same(a: Flat, b: Flat) -> bool {
    let [x, y] = minus(a, b).map(f64::from);
    ((x * x + y * y) as f32) < 9.999_999_4e-11
}

fn between(value: f32, a: f32, b: f32) -> f32 {
    clamp(value, a.min(b), a.max(b))
}

impl SnapPosition {
    pub fn new(point: Vec3) -> Self {
        Self::with_axis(point, SnapAxis::Both)
    }

    pub fn with_axis(point: Vec3, axis: SnapAxis) -> Self {
        Self { point, axis, kind: SnapType::Corner, face: Vector2Pair::default(), difference: Vec3::ZERO }
    }

    pub fn on_face(face: Vector2Pair, point: Vec3, axis: SnapAxis) -> Self {
        Self { point, axis, kind: SnapType::Face, face, difference: Vec3::ZERO }
    }

    pub fn set_new_diff(&mut self, difference: Vec3) {
        self.difference = match self.axis {
            SnapAxis::XAxis => vec3(0.0, difference.y, 0.0),
            SnapAxis::YAxis => vec3(0.0, 0.0, difference.z),
            SnapAxis::Both => Vec3::ZERO,
        };
    }

    pub fn set_new_point(&mut self, point: Vec3) {
        self.point = point;
    }

    pub fn has_reached_threshold(&mut self, mouse: Vec3, threshold: f32) -> Result<bool, EditorError> {
        let is_on_a_face = self.kind == SnapType::Face;
        if is_on_a_face {
            self.point = self.get_newface_snap_point(mouse)?;
        }
        let away = mouse - self.point;
        Ok(match self.axis {
            _ if is_on_a_face => f64::from(length(away)) > f64::from(threshold) * 2.0,
            SnapAxis::Both => length(away) > threshold,
            SnapAxis::XAxis => away.z.abs() > threshold,
            SnapAxis::YAxis => away.y.abs() > threshold,
        })
    }

    fn get_newface_snap_point(&self, mouse: Vec3) -> Result<Vec3, EditorError> {
        let Vector2Pair { vec_a: [ax, ay], vec_b: [bx, by] } = self.face;
        let on_the_face = match self.axis {
            SnapAxis::XAxis => vec3(0.0, ay, between(mouse.z, ax, bx)),
            SnapAxis::YAxis => vec3(0.0, between(mouse.y, ay, by), ax),
            SnapAxis::Both => return Err(EditorError::BothAxesOnAFace),
        };
        Ok(on_the_face + self.difference)
    }
}

#[derive(Clone, Copy, Debug)]
struct Nearest {
    distance: f32,
    to: Flat,
    argument: Flat,
}

const NOTHING_NEAR: Nearest = Nearest { distance: f32::INFINITY, to: [0.0; 2], argument: [0.0; 2] };

fn nearest_corner(positions: &[Flat], corners: &[Flat]) -> Nearest {
    let mut nearest = NOTHING_NEAR;
    for corner in corners {
        for position in positions {
            let distance = flat_length(minus(*position, *corner));
            if distance < nearest.distance {
                nearest = Nearest { distance, to: *corner, argument: *position };
            }
        }
    }
    nearest
}

fn axis_of(face: &Vector2Pair) -> SnapAxis {
    let is_nothing = |part: f32| part.partial_cmp(&0.0) == Some(std::cmp::Ordering::Equal);
    match minus(face.vec_a, face.vec_b).map(is_nothing) {
        [true, _] => SnapAxis::YAxis,
        [_, true] => SnapAxis::XAxis,
        _ => SnapAxis::Both,
    }
}

fn nearest_face(positions: &[Flat], faces: &[Vector2Pair]) -> (Nearest, Vector2Pair, SnapAxis) {
    let mut nearest = (NOTHING_NEAR, Vector2Pair::default(), SnapAxis::Both);
    for face in faces {
        let axis = axis_of(face);
        let Vector2Pair { vec_a: [ax, ay], vec_b: [bx, by] } = *face;
        for position in positions {
            let to = match axis {
                SnapAxis::XAxis => [clamp(position[0], ax, bx), ay],
                SnapAxis::YAxis => [ax, between(position[1], ay, by)],
                SnapAxis::Both => [0.0; 2],
            };
            let distance = flat_length(minus(*position, to));
            if distance < nearest.0.distance {
                nearest = (Nearest { distance, to, argument: *position }, *face, axis);
            }
        }
    }
    nearest
}

fn search(
    positions: &[Flat],
    corners: &[Flat],
    faces: &[Vector2Pair],
    connects_within: f32,
) -> Option<(SnapPosition, Flat)> {
    const A_FACE_IS_NEARER_BY: f32 = 0.5;
    let corner = nearest_corner(positions, corners);
    let (on_face, face, axis) = nearest_face(positions, faces);
    let takes_the_face =
        corner.distance >= on_face.distance && corner.distance - on_face.distance > A_FACE_IS_NEARER_BY;
    let (nearest, position) = if takes_the_face {
        let [x, y] = on_face.to;
        (on_face, SnapPosition::on_face(face, vec3(x, y, 0.0), axis))
    } else {
        let [x, y] = corner.to;
        (corner, SnapPosition::new(vec3(x, y, 0.0)))
    };
    (nearest.distance <= connects_within).then_some((position, nearest.argument))
}

fn is_valid(mask: SnapMask, tool: ToolState) -> bool {
    let own = if tool == ToolState::Dragging { SnapMask::Drag } else { SnapMask::Corner };
    mask == own || mask == SnapMask::None
}

impl LevelCreator {
    fn get_valid_snap_corners(&self, tool: ToolState) -> Vec<Flat> {
        let valid = self.snap_corners.iter().filter(|corner| is_valid(corner.mask, tool));
        valid.map(|corner| corner.point).collect()
    }

    fn get_valid_snap_faces(&self, tool: ToolState) -> Vec<Vector2Pair> {
        self.snap_faces.iter().filter(|face| is_valid(face.mask, tool)).map(|face| face.face).collect()
    }

    pub(super) fn search_for_snappable_objects(
        &self,
        positions: &[Flat],
        frame: &Frame<'_, impl Scene, impl Input>,
    ) -> Option<(SnapPosition, Flat)> {
        let tool = frame.managers.tools.current_tool_state();
        let faces = self.get_valid_snap_faces(tool);
        let near = |corners: &[Flat]| search(positions, corners, &faces, SNAP_CONNECT_THRESHOLD);
        if self.map_grid.using_grid(frame.scene) {
            near(&self.map_grid.grid_positions)
        } else {
            near(&self.get_valid_snap_corners(tool))
        }
    }
}

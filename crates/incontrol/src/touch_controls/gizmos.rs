use sf_physics::math::{Vec3, vec3};

use crate::touch_controls::Color;
use crate::{Rect, Vector2};

#[allow(clippy::approx_constant)]
const CIRCLE_VERTEX_LIST: [Vector2; 25] = {
    const fn at(x: f32, y: f32) -> Vector2 {
        Vector2 { x, y }
    }
    [
        at(0.0, 1.0),
        at(0.2588, 0.9659),
        at(0.5, 0.866),
        at(0.7071, 0.7071),
        at(0.866, 0.5),
        at(0.9659, 0.2588),
        at(1.0, 0.0),
        at(0.9659, -0.2588),
        at(0.866, -0.5),
        at(0.7071, -0.7071),
        at(0.5, -0.866),
        at(0.2588, -0.9659),
        at(0.0, -1.0),
        at(-0.2588, -0.9659),
        at(-0.5, -0.866),
        at(-0.7071, -0.7071),
        at(-0.866, -0.5),
        at(-0.9659, -0.2588),
        at(-1.0, -0.0),
        at(-0.9659, 0.2588),
        at(-0.866, 0.5),
        at(-0.7071, 0.7071),
        at(-0.5, 0.866),
        at(-0.2588, 0.9659),
        at(0.0, 1.0),
    ]
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum GizmoShape {
    Line { from: Vec3, to: Vec3 },
    Sphere { center: Vec3, radius: f32 },
}

#[derive(Clone, Debug)]
pub struct Gizmos {
    pub color: Color,
    pub shapes: Vec<(Color, GizmoShape)>,
}

impl Default for Gizmos {
    fn default() -> Self {
        Self { color: [1.0; 4], shapes: vec![] }
    }
}

impl Gizmos {
    pub fn draw_line(&mut self, from: Vec3, to: Vec3) {
        self.shapes.push((self.color, GizmoShape::Line { from, to }));
    }

    pub fn draw_sphere(&mut self, center: Vec3, radius: f32) {
        self.shapes.push((self.color, GizmoShape::Sphere { center, radius }));
    }

    fn draw_around(&mut self, corners: &[Vec3]) {
        for pair in corners.windows(2) {
            self.draw_line(pair[0], pair[1]);
        }
    }

    pub fn draw_circle_gizmo(&mut self, center: Vector2, radius: f32) {
        self.draw_around(&CIRCLE_VERTEX_LIST.map(|vertex| vertex.times(radius).plus(center).into()));
    }

    pub fn draw_oval_gizmo(&mut self, center: Vector2, size: Vector2) {
        let half = Vector2 { x: size.x / 2.0, y: size.y / 2.0 };
        self.draw_around(&CIRCLE_VERTEX_LIST.map(|vertex| vertex.scaled(half).plus(center).into()));
    }

    fn draw_corners(&mut self, [left, bottom, right, top]: [f32; 4]) {
        let corners = [(left, bottom), (right, bottom), (right, top), (left, top), (left, bottom)];
        self.draw_around(&corners.map(|(x, y)| vec3(x, y, 0.0)));
    }

    pub fn draw_rect_gizmo(&mut self, rect: Rect) {
        self.draw_corners([rect.x, rect.y, rect.x_max(), rect.y_max()]);
    }

    pub fn draw_rect_gizmo_around(&mut self, center: Vector2, size: Vector2) {
        let (across, up) = (size.x / 2.0, size.y / 2.0);
        self.draw_corners([center.x - across, center.y - up, center.x + across, center.y + up]);
    }
}

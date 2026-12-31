use sf_physics::math::{Quat, Vec3, vec3};
use sf_physics::script::{direction, turn_vector};

pub type Color = [f32; 4];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Line {
    pub from: Vec3,
    pub to: Vec3,
    pub color: Color,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Box {
    local_front_top_left: Vec3,
    local_front_top_right: Vec3,
    local_front_bottom_left: Vec3,
    local_front_bottom_right: Vec3,
    pub origin: Vec3,
}

fn turned_round(own: Vec3) -> Vec3 {
    own.map(|part| -part)
}

impl Box {
    pub fn new(origin: Vec3, half_extents: Vec3) -> Self {
        let Vec3 { x, y, z } = half_extents;
        Self {
            local_front_top_left: vec3(-x, y, -z),
            local_front_top_right: vec3(x, y, -z),
            local_front_bottom_left: vec3(-x, -y, -z),
            local_front_bottom_right: vec3(x, -y, -z),
            origin,
        }
    }

    pub fn turned(origin: Vec3, half_extents: Vec3, orientation: Quat) -> Self {
        let mut own = Self::new(origin, half_extents);
        own.rotate(orientation);
        own
    }

    pub fn rotate(&mut self, orientation: Quat) {
        for corner in [
            &mut self.local_front_top_left,
            &mut self.local_front_top_right,
            &mut self.local_front_bottom_left,
            &mut self.local_front_bottom_right,
        ] {
            *corner = rotate_point_around_pivot(*corner, Vec3::ZERO, orientation);
        }
    }

    pub fn front_top_left(&self) -> Vec3 {
        self.local_front_top_left + self.origin
    }

    pub fn front_top_right(&self) -> Vec3 {
        self.local_front_top_right + self.origin
    }

    pub fn front_bottom_left(&self) -> Vec3 {
        self.local_front_bottom_left + self.origin
    }

    pub fn front_bottom_right(&self) -> Vec3 {
        self.local_front_bottom_right + self.origin
    }

    pub fn back_top_left(&self) -> Vec3 {
        turned_round(self.local_front_bottom_right) + self.origin
    }

    pub fn back_top_right(&self) -> Vec3 {
        turned_round(self.local_front_bottom_left) + self.origin
    }

    pub fn back_bottom_left(&self) -> Vec3 {
        turned_round(self.local_front_top_right) + self.origin
    }

    pub fn back_bottom_right(&self) -> Vec3 {
        turned_round(self.local_front_top_left) + self.origin
    }
}

pub fn draw_box_cast_on_hit(
    origin: Vec3,
    half_extents: Vec3,
    orientation: Quat,
    direction: Vec3,
    hit_info_distance: f32,
    color: Color,
) -> Vec<Line> {
    let origin = cast_center_on_collision(origin, direction, hit_info_distance);
    draw_box(&Box::turned(origin, half_extents, orientation), color)
}

pub fn draw_box_cast_box(
    origin: Vec3,
    half_extents: Vec3,
    orientation: Quat,
    toward: Vec3,
    distance: f32,
    color: Color,
) -> Vec<Line> {
    let from = Box::turned(origin, half_extents, orientation);
    let to = Box::turned(origin + direction(toward) * distance, half_extents, orientation);
    let corners = [
        Box::back_bottom_left,
        Box::back_bottom_right,
        Box::back_top_left,
        Box::back_top_right,
        Box::front_top_left,
        Box::front_top_right,
        Box::front_bottom_left,
        Box::front_bottom_right,
    ];
    let mut lines: Vec<Line> =
        corners.into_iter().map(|corner| Line { from: corner(&from), to: corner(&to), color }).collect();
    lines.extend(draw_box(&from, color));
    lines.extend(draw_box(&to, color));
    lines
}

pub fn draw_box(own: &Box, color: Color) -> Vec<Line> {
    let front = [own.front_top_left(), own.front_top_right(), own.front_bottom_right(), own.front_bottom_left()];
    let back = [own.back_top_left(), own.back_top_right(), own.back_bottom_right(), own.back_bottom_left()];
    let around = |corners: [Vec3; 4]| (0..4).map(move |from| (corners[from], corners[(from + 1) % 4]));
    let lines = around(front).chain(around(back)).chain(front.into_iter().zip(back));
    lines.map(|(from, to)| Line { from, to, color }).collect()
}

fn cast_center_on_collision(origin: Vec3, toward: Vec3, hit_info_distance: f32) -> Vec3 {
    origin + direction(toward) * hit_info_distance
}

fn rotate_point_around_pivot(point: Vec3, pivot: Vec3, rotation: Quat) -> Vec3 {
    pivot + turn_vector(rotation, point - pivot)
}

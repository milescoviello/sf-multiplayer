use glam::{Affine3A, Mat4, Vec2, Vec3};

pub type Corners = [Vec3; 4];

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Ink {
    Image,
    Letters { sharpness: f32, edge: f32 },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    pub image: Option<usize>,
    pub ink: Ink,
    pub color: [f32; 4],
    pub place: Affine3A,
    pub origin: Vec3,
    pub quads: Vec<[(Vec3, Vec2); 4]>,
    pub masks: Vec<Corners>,
    pub element: usize,
    pub is_a_mesh_of_its_own: bool,
}

impl Sheet {
    pub fn corners(&self) -> impl Iterator<Item = Vec3> + '_ {
        self.quads.iter().flatten().map(|(at, _)| self.place.transform_point3(*at))
    }

    /// The mesh of a text has room for more letters, and the unused ones lie at its origin and count for its size.
    fn corners_of_the_mesh(&self) -> Corners {
        let unused = matches!(self.ink, Ink::Letters { .. }).then_some(self.origin);
        let [low, high] = around(self.quads.iter().flatten().map(|(at, _)| *at).chain(unused));
        let corners = [low, Vec3 { x: high.x, ..low }, high, Vec3 { x: low.x, ..high }];
        corners.map(|corner| self.place.transform_point3(corner))
    }

    pub fn is_in_view(&self, clip_from_world: Mat4) -> bool {
        let corners = || self.corners().map(|at| clip_from_world.project_point3(at));
        let is_beside = |axis: usize| corners().all(|at| at[axis] < -1.0) || corners().all(|at| at[axis] > 1.0);
        !is_beside(0) && !is_beside(1)
    }
}

fn around(places: impl Iterator<Item = Vec3>) -> [Vec3; 2] {
    places.fold([Vec3::INFINITY, Vec3::NEG_INFINITY], |[low, high], at| [low.min(at), high.max(at)])
}

/// A text in the scene is a mesh like any other, and only the rest of a screen is one canvas for the order of drawing.
pub fn drawn_as_one(screen: &[Sheet]) -> impl Iterator<Item = &[Sheet]> {
    let (meshes, canvas) = screen.split_at(screen.partition_point(|sheet| sheet.is_a_mesh_of_its_own));
    meshes.chunks(1).chain((!canvas.is_empty()).then_some(canvas))
}

pub fn middle_of(canvas: &[Sheet]) -> Vec3 {
    let [low, high] = around(canvas.iter().flat_map(Sheet::corners_of_the_mesh));
    (low + high) * 0.5
}

#[cfg(test)]
mod tests {
    use super::{Affine3A, Ink, Sheet, Vec2, Vec3, drawn_as_one, middle_of};

    #[test]
    fn a_text_in_the_scene_is_drawn_apart_from_the_canvas_around_it() {
        let picture = Sheet {
            image: None,
            ink: Ink::Image,
            color: [1.0; 4],
            place: Affine3A::IDENTITY,
            origin: Vec3::ZERO,
            quads: vec![[Vec3::X, Vec3::X, Vec3::X, Vec3::X].map(|at| (at, Vec2::ZERO))],
            masks: vec![],
            element: 1,
            is_a_mesh_of_its_own: false,
        };
        let letters = Ink::Letters { sharpness: 1.0, edge: 0.5 };
        let title = Sheet { ink: letters, element: 0, is_a_mesh_of_its_own: true, ..picture.clone() };
        let screen = [title, picture.clone(), Sheet { ink: letters, ..picture }];
        let parts: Vec<_> = drawn_as_one(&screen).map(|part| (part.len(), middle_of(part).x)).collect();
        assert_eq!(parts, [(1, 0.5), (2, 0.5)], "unused letters lie at the origin");
    }
}

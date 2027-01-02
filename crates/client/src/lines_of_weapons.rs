use std::collections::HashMap;

use glam::Affine3A;
use sf_maps::draw::{LineLook, Scene};

use crate::line::Stroke;
use crate::place::Placed;
use crate::set_line_positions::{LineRenderer, SetLinePositions};
use crate::weapons::Model;

struct Lines {
    looks: Vec<LineLook>,
    from_the_weapon: Vec<Affine3A>,
}

impl Lines {
    fn of(scene: &Scene) -> Option<Self> {
        let placed = Placed::of(scene);
        let shown = scene.lines.iter().filter(|(node, _)| placed.shown[*node]);
        let looks: Vec<_> = shown.map(|(_, look)| look.clone()).collect();
        let root = placed.world.first()?.inverse();
        (!looks.is_empty())
            .then(|| Self { looks, from_the_weapon: placed.world.iter().map(|own| root * *own).collect() })
    }
}

pub struct LinesOfWeapons {
    lines: HashMap<Model, Lines>,
}

impl LinesOfWeapons {
    pub fn new(held: &[Scene], dropped: &[Option<Scene>]) -> Self {
        let held = (0..).zip(held).map(|(weapon, scene)| (Model::Held(weapon), Some(scene)));
        let dropped = (0..).zip(dropped).map(|(weapon, scene)| (Model::Dropped(weapon), scene.as_ref()));
        let lines = held.chain(dropped).filter_map(|(model, scene)| Some((model, Lines::of(scene?)?)));
        Self { lines: lines.collect() }
    }

    pub fn strokes(&self, model: Model, weapon: Affine3A) -> impl Iterator<Item = Stroke<'_>> {
        let own = self.lines.get(&model);
        own.into_iter().flat_map(move |Lines { looks, from_the_weapon }| {
            looks.iter().map(move |look| {
                let at = |node: usize| (weapon * from_the_weapon[node]).translation.into();
                let LineRenderer { positions: points, shared_material: material } =
                    SetLinePositions::from(look).update(look.material, false, at);
                let LineLook { corner_vertices, cap_vertices, width, .. } = *look;
                Stroke { material, points, corner_vertices, cap_vertices, width, width_along: &look.width_along }
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use glam::{Affine3A, Quat, Vec3};
    use sf_maps::Curve;
    use sf_maps::draw::{LineLook, Node, Scene};

    use super::LinesOfWeapons;
    use crate::weapons::Model;

    #[test]
    fn a_bow_on_the_ground_keeps_its_string() {
        let node = |parent: Option<usize>, position: [f32; 3]| Node {
            name: String::new(),
            parent,
            active: true,
            position,
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            layer: 0,
            mass: None,
            scripts: vec![],
        };
        let string = LineLook {
            material: Some(3),
            hurt_material: None,
            points: vec![],
            through: vec![1, 2],
            width: 0.1,
            width_along: Curve::default(),
            corner_vertices: 0,
            cap_vertices: 0,
            layer: 0,
            order: 0,
        };
        let nodes = vec![node(None, [5.0; 3]), node(Some(0), [0.0, 1.0, 0.0]), node(Some(0), [0.0, -1.0, 0.0])];
        let bow = Scene { nodes, lines: vec![(0, string)], ..Scene::default() };
        let lines = LinesOfWeapons::new(&[Scene::default()], &[None, Some(bow)]);
        let on_the_ground = Affine3A::from_rotation_translation(Quat::IDENTITY, Vec3::new(0.0, 2.0, 7.0));
        let strokes: Vec<_> = lines.strokes(Model::Dropped(1), on_the_ground).collect();
        assert_eq!(strokes.len(), 1);
        assert_eq!(
            (strokes[0].material, strokes[0].points.as_slice()),
            (Some(3), &[Vec3::new(0.0, 3.0, 7.0), Vec3::new(0.0, 1.0, 7.0)][..])
        );
        assert_eq!(lines.strokes(Model::Held(0), on_the_ground).count(), 0);
    }
}

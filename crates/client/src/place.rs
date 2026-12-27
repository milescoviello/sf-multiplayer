use std::collections::HashMap;

use glam::{Affine3A, Mat3A, Quat, Vec2, Vec3};
use sf_maps::draw::Scene;

const BACKGROUND_AT: Vec3 = Vec3::new(15.0, 0.0, 0.0);

struct Step {
    parent: Option<usize>,
    local: Affine3A,
    is_background: bool,
}

pub struct Placed {
    steps: Vec<Step>,
    pub world: Vec<Affine3A>,
    pub shown: Vec<bool>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moved {
    pub position: [f32; 2],
    pub up: [f32; 2],
}

pub fn turned(up: [f32; 2]) -> Mat3A {
    let up = Vec3::new(0.0, up[0], up[1]).normalize_or(Vec3::Y);
    Mat3A::from_cols(Vec3::X.into(), up.into(), Vec3::X.cross(up).into())
}

pub fn facing(toward: Vec2) -> Quat {
    let forward = Vec3::new(0.0, toward.x, toward.y).normalize_or(Vec3::Z);
    let right = Vec3::Y.cross(forward).normalize_or(Vec3::X);
    Quat::from_mat3a(&Mat3A::from_cols(right.into(), forward.cross(right).into(), forward.into()))
}

impl Placed {
    pub fn of(scene: &Scene) -> Self {
        let mut steps = Vec::with_capacity(scene.nodes.len());
        let mut shown: Vec<bool> = Vec::with_capacity(scene.nodes.len());
        for node in &scene.nodes {
            let has = |script: &str| node.scripts.iter().any(|name| &**name == script);
            let position = if has("MapInfo") { Vec3::ZERO } else { Vec3::from(node.position) };
            let turn = Quat::from_array(node.rotation);
            let local = Affine3A::from_scale_rotation_translation(node.scale.into(), turn, position);
            steps.push(Step { parent: node.parent, local, is_background: has("BackGround") });
            shown.push(node.active && node.parent.is_none_or(|parent| shown[parent]));
        }
        let mut placed = Self { steps, world: Vec::new(), shown };
        placed.world = placed.with(&HashMap::new());
        placed
    }

    pub fn is_background(&self, node: usize) -> bool {
        std::iter::successors(Some(node), |node| self.steps[*node].parent).any(|node| self.steps[node].is_background)
    }

    pub fn with(&self, moved: &HashMap<usize, Moved>) -> Vec<Affine3A> {
        self.changed(|index, mut placed| {
            if let Some(moved) = moved.get(&index) {
                let scale = placed.to_scale_rotation_translation().0;
                placed.matrix3 = turned(moved.up) * Mat3A::from_diagonal(scale);
                placed.translation.y = moved.position[0];
                placed.translation.z = moved.position[1];
            }
            placed
        })
    }

    pub fn changed(&self, change: impl Fn(usize, Affine3A) -> Affine3A) -> Vec<Affine3A> {
        let mut world: Vec<Affine3A> = Vec::with_capacity(self.steps.len());
        for (index, step) in self.steps.iter().enumerate() {
            let mut placed = step.parent.map_or(step.local, |parent| world[parent] * step.local);
            if step.is_background {
                placed.translation = BACKGROUND_AT.into();
            }
            world.push(change(index, placed));
        }
        world
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use glam::{Affine3A, Vec3};

    use super::{Moved, Placed, Step};

    #[test]
    fn what_hangs_on_a_moved_object_moves_and_turns_with_it() {
        let step = |parent, at: Vec3| Step { parent, local: Affine3A::from_translation(at), is_background: false };
        let steps = vec![step(None, Vec3::new(-1.0, 5.0, 5.0)), step(Some(0), Vec3::Y * 2.0)];
        let placed = Placed { steps, world: Vec::new(), shown: Vec::new() };
        let moved = HashMap::from([(0, Moved { position: [1.0, 3.0], up: [0.0, 1.0] })]);
        let world = placed.with(&moved);
        assert!(Vec3::from(world[0].translation).abs_diff_eq(Vec3::new(-1.0, 1.0, 3.0), 1e-6));
        assert!(Vec3::from(world[1].translation).abs_diff_eq(Vec3::new(-1.0, 1.0, 5.0), 1e-6));
    }
}

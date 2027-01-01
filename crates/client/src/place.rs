use std::collections::{BTreeSet, HashMap};

use glam::{Affine3A, Mat3A, Quat, Vec2, Vec3};
use sf_maps::draw::Scene;
use sf_physics::math::{self, Transform, vec3};
use sf_physics::unity::{Local, Object};

const BACKGROUND_AT: math::Vec3 = vec3(15.0, 0.0, 0.0);

struct Step {
    parent: Option<usize>,
    local: Affine3A,
    own: Local,
    is_background: bool,
    is_active: bool,
}

pub struct Background {
    pub scale: f32,
    pub moved: HashMap<usize, Local>,
}

impl Default for Background {
    fn default() -> Self {
        Self { scale: 1.0, moved: HashMap::new() }
    }
}

#[derive(Default)]
pub struct Placed {
    steps: Vec<Step>,
    stored: Vec<Affine3A>,
    pub world: Vec<Affine3A>,
    pub shown: Vec<bool>,
    pub background: Background,
}

pub fn facing(toward: Vec2) -> Quat {
    let forward = Vec3::new(0.0, toward.x, toward.y).normalize_or(Vec3::Z);
    let right = Vec3::Y.cross(forward).normalize_or(Vec3::X);
    Quat::from_mat3a(&Mat3A::from_cols(right.into(), forward.cross(right).into(), forward.into()))
}

pub fn matrix_of(object: &Object) -> Affine3A {
    let (turn, at) = object.matrix_of_looks();
    let [x, y, z] = turn.columns.map(|side| Vec3::from_array(side.to_array()));
    Affine3A {
        matrix3: Mat3A::from_cols(x.into(), y.into(), z.into()),
        translation: Vec3::from_array(at.to_array()).into(),
    }
}

impl Placed {
    pub fn of(scene: &Scene) -> Self {
        let mut steps = Vec::with_capacity(scene.nodes.len());
        let mut objects: Vec<Object> = Vec::with_capacity(scene.nodes.len());
        for node in &scene.nodes {
            let has = |script: &str| node.scripts.iter().any(|name| &**name == script);
            let position = if has("MapInfo") { Vec3::ZERO } else { Vec3::from(node.position) };
            let turn = Quat::from_array(node.rotation);
            let local = Affine3A::from_scale_rotation_translation(node.scale.into(), turn, position);
            let above = node.parent.map_or_else(Object::world, |parent| objects[parent].clone());
            let own = Local {
                position: vec3(position.x, position.y, position.z),
                rotation: math::Quat { x: turn.x, y: turn.y, z: turn.z, w: turn.w },
                scale: vec3(node.scale[0], node.scale[1], node.scale[2]),
            };
            objects.push(above.holding(own));
            let (is_background, is_active) = (has("BackGround"), node.active);
            steps.push(Step { parent: node.parent, local, own, is_background, is_active });
        }
        let stored = objects.iter().map(matrix_of).collect();
        let mut placed = Self { steps, stored, ..Self::default() };
        placed.world = placed.with(&HashMap::new());
        placed.shown = placed.shown_with(&HashMap::new());
        placed
    }

    pub fn background_of(&self, node: usize) -> Option<usize> {
        std::iter::successors(Some(node), |node| self.steps[*node].parent).find(|node| self.steps[*node].is_background)
    }

    pub fn is_background(&self, node: usize) -> bool {
        self.background_of(node).is_some()
    }

    pub fn with_what_is_above(&self, nodes: impl IntoIterator<Item = usize>) -> Vec<usize> {
        nodes.into_iter().flat_map(|node| self.with_all_above(node)).collect::<BTreeSet<_>>().into_iter().collect()
    }

    pub fn with_all_above(&self, node: usize) -> impl Iterator<Item = usize> + '_ {
        std::iter::successors(Some(node), |node| self.steps[*node].parent)
    }

    /// An object that is switched on puts what its children draw into the engine's list before its own.
    pub fn ranks_children_first(&self) -> Vec<i32> {
        let mut children = vec![vec![]; self.steps.len()];
        let mut left = vec![];
        for (node, step) in self.steps.iter().enumerate() {
            step.parent.map_or(&mut left, |parent| &mut children[parent]).push(node);
        }
        let mut order = Vec::with_capacity(self.steps.len());
        while let Some(node) = left.pop() {
            order.push(node);
            left.append(&mut children[node]);
        }
        let mut ranks = vec![0; self.steps.len()];
        for (rank, node) in (0..).zip(order.into_iter().rev()) {
            ranks[node] = rank;
        }
        ranks
    }

    pub fn shown_with(&self, switched: &HashMap<usize, bool>) -> Vec<bool> {
        let mut shown: Vec<bool> = Vec::with_capacity(self.steps.len());
        for (node, step) in self.steps.iter().enumerate() {
            let is_active = switched.get(&node).copied().unwrap_or(step.is_active);
            shown.push(is_active && step.parent.is_none_or(|parent| shown[parent]));
        }
        shown
    }

    #[must_use]
    pub fn only(&self, rising_nodes: &[usize]) -> Self {
        let step = |node: &usize| {
            let step = &self.steps[*node];
            Step { parent: step.parent.and_then(|parent| rising_nodes.binary_search(&parent).ok()), ..*step }
        };
        Self {
            steps: rising_nodes.iter().map(step).collect(),
            stored: rising_nodes.iter().map(|node| self.stored[*node]).collect(),
            world: rising_nodes.iter().map(|node| self.world[*node]).collect(),
            shown: rising_nodes.iter().map(|node| self.shown[*node]).collect(),
            background: Background::default(),
        }
    }

    fn object(&self, node: usize, local: impl Fn(usize) -> Local) -> Object {
        let above = std::iter::successors(self.steps[node].parent, |node| self.steps[*node].parent);
        Object::new(local(node), above.map(&local).collect::<Vec<_>>())
    }

    pub fn own(&self, node: usize) -> Local {
        self.steps[node].own
    }

    /// The engine adds up a place from the node to the root, so it ends in other last bits than one from the root down.
    pub fn hanging_from<'a>(&self, node: usize, moved: impl Fn(usize) -> Option<&'a Object>) -> Object {
        let (here, above) = (moved(node), self.steps[node].parent);
        here.cloned().unwrap_or_else(|| {
            above.map_or_else(Object::world, |above| self.hanging_from(above, moved)).holding(self.steps[node].own)
        })
    }

    fn on_the_background(&self, node: usize) -> Option<Affine3A> {
        let background = self.background_of(node)?;
        let Background { scale, moved } = &self.background;
        let stored = |node: usize| self.steps[node].own;
        let above = self.steps[background].parent.map_or_else(Object::world, |node| self.object(node, stored));
        let behind = Transform { position: BACKGROUND_AT, rotation: math::Quat::IDENTITY };
        let Local { position, .. } = above.local(&behind, vec3(1.0, 1.0, 1.0));
        let local = |node: usize| match stored(node) {
            own if node == background => Local { position, scale: own.scale * *scale, ..own },
            own => moved.get(&node).copied().unwrap_or(own),
        };
        Some(matrix_of(&self.object(node, local)))
    }

    pub fn with(&self, moved: &HashMap<usize, Object>) -> Vec<Affine3A> {
        let mut hangs_on_moved: Vec<bool> = Vec::with_capacity(self.steps.len());
        let place = |(node, step): (usize, &Step)| {
            let is_moved = moved.contains_key(&node) || step.parent.is_some_and(|parent| hangs_on_moved[parent]);
            hangs_on_moved.push(is_moved);
            let placed = || match moved.get(&node) {
                Some(object) => matrix_of(object),
                None if is_moved => matrix_of(&self.hanging_from(node, |node| moved.get(&node))),
                None => self.stored[node],
            };
            self.on_the_background(node).unwrap_or_else(placed)
        };
        self.steps.iter().enumerate().map(place).collect()
    }

    pub fn changed(&self, change: impl Fn(usize, Affine3A) -> Affine3A) -> Vec<Affine3A> {
        self.changed_with_locals(&[], change)
    }

    pub fn changed_with_locals(
        &self,
        locals: &[Affine3A],
        change: impl Fn(usize, Affine3A) -> Affine3A,
    ) -> Vec<Affine3A> {
        let mut world: Vec<Affine3A> = Vec::with_capacity(self.steps.len());
        let mut is_as_stored: Vec<bool> = Vec::with_capacity(self.steps.len());
        for (index, step) in self.steps.iter().enumerate() {
            let local = locals.get(index).unwrap_or(&step.local);
            let has_moved = *local != step.local || step.parent.is_some_and(|parent| !is_as_stored[parent]);
            let placed = match step.parent {
                _ if !has_moved => self.stored[index],
                Some(parent) => world[parent] * *local,
                None => *local,
            };
            let changed = change(index, placed);
            is_as_stored.push(changed == self.stored[index]);
            world.push(changed);
        }
        world
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use glam::{Affine3A, Vec3, vec3};

    use sf_physics::math::{Quat, Transform, vec3 as vector};
    use sf_physics::unity::{Local, Object, about_an_axis};

    use super::{Placed, Step};

    fn step(parent: Option<usize>, at: Vec3) -> Step {
        let (rotation, scale) = (Quat::IDENTITY, vector(1.0, 1.0, 1.0));
        let own = Local { position: vector(at.x, at.y, at.z), rotation, scale };
        Step { parent, local: Affine3A::from_translation(at), own, is_background: false, is_active: true }
    }

    #[test]
    fn a_child_with_a_place_of_its_own_still_hangs_from_its_parent() {
        let steps = vec![step(None, Vec3::X), step(Some(0), Vec3::Y), step(Some(1), Vec3::Z)];
        let stored = [Vec3::X, Vec3::X + Vec3::Y, Vec3::ONE].map(Affine3A::from_translation).to_vec();
        let whole = Placed { steps, world: stored.clone(), stored, shown: vec![true; 3], ..Placed::default() };
        let locals = [Vec3::X, Vec3::Y * 5.0, Vec3::Z].map(Affine3A::from_translation);
        let moved = |index, placed| if index == 0 { Affine3A::from_translation(Vec3::X * 9.0) } else { placed };
        let at = |world: Vec<Affine3A>| world.iter().map(|placed| Vec3::from(placed.translation)).collect::<Vec<_>>();
        let resting = whole.changed_with_locals(&locals, |_, placed| placed);
        assert_eq!(at(resting), [Vec3::X, vec3(1.0, 5.0, 0.0), vec3(1.0, 5.0, 1.0)]);
        let flying = whole.changed_with_locals(&locals, moved);
        assert_eq!(at(flying), [vec3(9.0, 0.0, 0.0), vec3(9.0, 5.0, 0.0), vec3(9.0, 5.0, 1.0)]);
    }

    #[test]
    fn children_come_before_their_parent_and_after_the_children_before_them() {
        let steps = Vec::from([None, Some(0), Some(1), Some(0), None, Some(4)].map(|parent| step(parent, Vec3::ZERO)));
        assert_eq!(Placed { steps, ..Placed::default() }.ranks_children_first(), [3, 1, 0, 2, 5, 4]);
    }

    #[test]
    fn what_hangs_on_a_moved_limb_is_rounded_by_the_root_far_above_it() {
        let placed =
            Placed { steps: vec![step(None, Vec3::ZERO), step(Some(0), Vec3::Y * -0.52)], ..Placed::default() };
        let local = |y| Local { position: vector(0.0, y, 0.0), rotation: Quat::IDENTITY, scale: vector(1.0, 1.0, 1.0) };
        let limb = Object::new(local(-10.123_456), [local(8.0)]);
        let found = placed.hanging_from(1, |node| (node == 0).then_some(&limb)).place().position.y;
        let steps = f64::from(found) * f64::from(1 << 20);
        assert_eq!((found, steps.fract()), ((-10.123_456 - 0.52) + 8.0, 0.0));
    }

    #[test]
    fn a_sprite_belongs_to_the_background_it_hangs_on() {
        let step = |parent, is_background| Step { is_background, ..step(parent, Vec3::ZERO) };
        let steps = vec![step(None, false), step(Some(0), true), step(Some(1), false), step(Some(0), true)];
        let placed = Placed { steps, ..Placed::default() };
        assert_eq!([0, 1, 2, 3].map(|node| placed.background_of(node)), [None, Some(1), Some(1), Some(3)]);
    }

    #[test]
    fn what_a_map_switches_is_shown_with_all_that_hangs_on_it() {
        let step = |parent, is_active| Step { is_active, ..step(parent, Vec3::ZERO) };
        let steps = vec![step(None, true), step(Some(0), false), step(Some(1), true)];
        let placed = Placed { steps, ..Placed::default() };
        let shown = |switched: &[(usize, bool)]| placed.shown_with(&switched.iter().copied().collect());
        assert_eq!(shown(&[]), [true, false, false]);
        assert_eq!(shown(&[(1, true)]), [true; 3]);
        assert_eq!(shown(&[(0, false), (1, true)]), [false; 3]);
    }

    #[test]
    fn a_part_of_a_scene_is_placed_like_the_whole() {
        let steps = vec![step(None, Vec3::X), step(None, Vec3::Z), step(Some(1), Vec3::Y), step(Some(2), Vec3::Y)];
        let at = [Vec3::X, Vec3::Z, Vec3::Z + Vec3::Y, Vec3::Z + Vec3::Y * 2.0];
        let stored = at.map(Affine3A::from_translation).to_vec();
        let whole = Placed { steps, world: stored.clone(), stored, shown: vec![true; 4], ..Placed::default() };
        let nodes = whole.with_what_is_above([3]);
        assert_eq!(nodes, [1, 2, 3]);
        let moved = |scene: &Placed, node: usize| {
            scene.changed(|index, placed| if index == node { Affine3A::from_scale(Vec3::splat(2.0)) } else { placed })
        };
        assert_eq!(moved(&whole.only(&nodes), 1), moved(&whole, 2)[1..]);
    }

    #[test]
    fn what_hangs_on_a_moved_object_moves_and_turns_with_it() {
        let steps = vec![step(None, Vec3::new(-1.0, 5.0, 5.0)), step(Some(0), Vec3::Y * 2.0)];
        let stored = [5.0, 7.0].map(|height| Affine3A::from_translation(Vec3::new(-1.0, height, 5.0))).to_vec();
        let placed = Placed { steps, stored, ..Placed::default() };
        let moved_to = about_an_axis(vector(1.0, 0.0, 0.0), 90.0);
        let moved_to = Object::alone(&Transform { rotation: moved_to, position: vector(-1.0, 1.0, 3.0) });
        let moved = HashMap::from([(0, moved_to)]);
        let world = placed.with(&moved);
        assert!(Vec3::from(world[0].translation).abs_diff_eq(Vec3::new(-1.0, 1.0, 3.0), 1e-6));
        assert!(Vec3::from(world[1].translation).abs_diff_eq(Vec3::new(-1.0, 1.0, 5.0), 1e-6));
    }
    #[test]
    fn what_hangs_on_the_background_moves_with_its_script_and_the_background_stays_behind_everything() {
        let background = Step { is_background: true, ..step(Some(0), Vec3::Y * 9.0) };
        let mut steps = vec![step(None, Vec3::Z * -40.0), background, step(Some(1), Vec3::Z)];
        steps[0].own.scale = vector(1.0, 4.0, 1.0);
        let mut placed = Placed { steps, stored: vec![Affine3A::IDENTITY; 3], ..Placed::default() };
        let pulse = Local { scale: vector(3.0, 3.0, 3.0), ..placed.steps[2].own };
        placed.background.scale = 2.0;
        placed.background.moved = HashMap::from([(2, pulse)]);
        let far = Object::alone(&Transform { position: vector(70.0, 70.0, 70.0), ..Transform::IDENTITY });
        let slid = [0, 1, 2].map(|node| (node, far.clone()));
        let world = placed.with(&HashMap::from(slid));
        assert_eq!(world[0].translation, Vec3::splat(70.0).into());
        let placed_at =
            |at: Vec3, scale: f32| Affine3A::from_translation(at) * Affine3A::from_scale(vec3(1.0, 4.0, 1.0) * scale);
        assert_eq!(world[1], placed_at(vec3(15.0, 0.0, 0.0), 2.0));
        let on_it = placed_at(vec3(15.0, 0.0, 2.0), 6.0);
        assert_eq!(world[2], on_it);
    }
}

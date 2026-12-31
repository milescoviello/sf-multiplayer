use sf_physics::math::{Quat, vec3};

use crate::action::Action;
use crate::map_space::MapSpace;
use crate::scene::{Scene, Thing};

#[derive(Clone, Debug)]
pub struct MapGrid {
    parent: Thing,
    pub grid_positions: Vec<[f32; 2]>,
    pub snap_x: i32,
    pub snap_y: i32,
    on_changed: Vec<Action>,
}

impl MapGrid {
    pub fn new(space: &MapSpace, size_x: i32, scene: &mut impl Scene) -> Self {
        let line_cube = scene.create_cube();
        scene.set_local_scale(line_cube, vec3(0.1, 0.1, 0.1));
        scene.set_active(line_cube, false);
        scene.set_name(line_cube, "GridLine");
        let steepness = space.get_length_in_y() / space.get_length_in_x();
        let size_y = (f64::from(size_x) * f64::from(steepness.abs())) as i32;
        let own = Self::populate(space, [size_x, size_y], line_cube, scene);
        scene.set_active(own.parent, false);
        own
    }

    fn populate(space: &MapSpace, [size_x, size_y]: [i32; 2], line_cube: Thing, scene: &mut impl Scene) -> Self {
        let parent = scene.create("GridParent");
        let start = space.bot_left();
        let (across, up) = (space.get_length_in_x() / size_x as f32, space.get_length_in_y() / size_y as f32);
        let further = |from: f32, steps: i32, by: f32| (f64::from(from) + f64::from(steps) * f64::from(by)) as f32;
        let column = |i: i32| {
            let x = further(start.z, i, across);
            (0..=size_y).map(move |j| [x, if j == 0 { start.y } else { further(start.y, j, up) }])
        };
        let grid_positions: Vec<[f32; 2]> = (0..=size_x).flat_map(column).collect();
        for [x, y] in &grid_positions {
            let line = scene.copy_at(line_cube, vec3(0.0, *y, *x), Quat::IDENTITY);
            scene.set_parent(line, parent);
            scene.set_active(line, true);
        }
        Self { parent, grid_positions, snap_x: 0, snap_y: 0, on_changed: vec![] }
    }

    pub fn using_grid(&self, scene: &impl Scene) -> bool {
        scene.is_active_in_hierarchy(self.parent)
    }

    #[must_use]
    pub fn show_or_hide(&mut self, show: bool, scene: &mut impl Scene) -> Vec<Action> {
        if show { self.show(scene) } else { self.hide(scene) }
    }

    #[must_use]
    pub fn show(&mut self, scene: &mut impl Scene) -> Vec<Action> {
        self.switch(true, scene)
    }

    #[must_use]
    pub fn hide(&mut self, scene: &mut impl Scene) -> Vec<Action> {
        self.switch(false, scene)
    }

    fn switch(&mut self, on: bool, scene: &mut impl Scene) -> Vec<Action> {
        if self.using_grid(scene) == on {
            return vec![];
        }
        scene.set_active(self.parent, on);
        self.on_changed.clone()
    }

    pub fn add_on_snap_changed_action(&mut self, action: Action) {
        self.on_changed.push(action);
    }
}

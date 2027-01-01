use sf_physics::math::{Quat, Vec3, vec3};

use super::{Done, LevelCreator, SnapAxis, living, moved};
use crate::error::EditorError;
use crate::frame::Frame;
use crate::input::Input;
use crate::level_manager::generate_new_seed;
use crate::level_object::LevelObjectId;
use crate::scene::{Scene, Thing, in_words};

const IN_FRONT: f32 = 2.0;
const SMALLEST_BLOCK: f32 = 0.5;

fn size_between(start: Vec3, end: Vec3) -> Vec3 {
    vec3(1.0, start.y - end.y, start.z - end.z)
}

fn half_of(size: Vec3) -> Vec3 {
    vec3(0.0, size.y / 2.0, size.z / 2.0)
}

fn lay_the_ground(ground: Thing, on: Thing, scene: &mut impl Scene) -> Vec3 {
    let (position, size) = (scene.position(on), scene.lossy_scale(on));
    let top = moved(position.y, size.y.abs(), 2.0);
    let before = scene.lossy_scale(ground);
    scene.set_local_scale(ground, vec3(1.0, before.y, size.z));
    let half_a_ground = scene.lossy_scale(ground).y / 2.0;
    scene.set_position(ground, vec3(1.0, top - half_a_ground, position.z));
    before
}

impl LevelCreator {
    pub(super) fn check_for_drag_input(&mut self, frame: &mut Frame<'_, impl Scene, impl Input>) -> Done {
        if Self::holds_place(frame) {
            if !frame.managers.inputs.did_click_place(frame.input) {
                self.update_drag(frame)?;
            } else if !Self::is_outside(frame) {
                self.begin_drag(frame);
            }
        }
        if frame.managers.inputs.did_released_mouse(frame.input) {
            self.end_drag(frame)?;
        }
        Ok(())
    }

    pub(super) fn update_drag(&mut self, frame: &mut Frame<'_, impl Scene, impl Input>) -> Done {
        if !self.is_dragging {
            return Ok(());
        }
        let (mouse, snapped) = (self.mouse_position, self.current_snap_position.point);
        if self.is_snapping && !self.map_grid.using_grid(frame.scene) {
            match self.current_snap_position.axis {
                SnapAxis::XAxis => self.current_snap_position.set_new_point(vec3(IN_FRONT, mouse.y, snapped.z)),
                SnapAxis::YAxis => self.current_snap_position.set_new_point(vec3(IN_FRONT, snapped.y, mouse.z)),
                SnapAxis::Both => {}
            }
        }
        self.end_drag_position =
            if self.is_snapping { self.current_snap_position.point } else { vec3(IN_FRONT, mouse.y, mouse.z) };
        let size = size_between(self.begin_drag_position, self.end_drag_position);
        let middle = self.begin_drag_position - half_of(size);
        frame.scene.set_position(self.drag_window, middle);
        if frame.managers.tools.is_mirroring() {
            let mirrored = self.get_mirrored_position(middle, frame.scene);
            frame.scene.set_position(self.drag_window_mirror, mirrored);
            frame.scene.set_local_scale(self.drag_window_mirror, size);
        }
        frame.scene.set_local_scale(self.drag_window, size);
        self.update_temp_ground(frame)
    }

    fn update_temp_ground(&self, frame: &mut Frame<'_, impl Scene, impl Input>) -> Done {
        let scene = &mut *frame.scene;
        let ground = living(self.drag_ground_object, scene).ok_or(EditorError::Gone("dragged ground"))?;
        lay_the_ground(ground, self.drag_window, scene);
        if frame.managers.tools.is_mirroring() {
            let mirror = living(self.drag_ground_object_mirror, scene);
            let mirror = mirror.ok_or(EditorError::Gone("mirrored ground"))?;
            let before = lay_the_ground(mirror, self.drag_window_mirror, scene);
            let at = in_words(scene.position(mirror));
            scene.info(format!("DragObj Mirrror: {at} Scale: {}", in_words(before)));
        }
        Ok(())
    }

    fn end_drag(&mut self, frame: &mut Frame<'_, impl Scene, impl Input>) -> Done {
        if !self.is_dragging {
            return Ok(());
        }
        self.is_dragging = false;
        frame.scene.info(format!("End Drag! {}", in_words(self.end_drag_position)));
        frame.scene.set_active(self.drag_window, false);
        frame.scene.set_active(self.drag_window_mirror, false);
        let [start, end] = [self.begin_drag_position, self.end_drag_position].map(|at| vec3(0.0, at.y, at.z));
        let is_mirroring = frame.managers.tools.is_mirroring();
        let is_on_both_sides = self.map_space.is_on_different_sides(start, end);
        let (start, end) =
            if is_on_both_sides && is_mirroring { self.on_both_sides(start, end, frame.scene) } else { (start, end) };
        self.place_dragged_object(start, end, is_mirroring && !is_on_both_sides, frame)?;
        for ground in [self.drag_ground_object, self.drag_ground_object_mirror] {
            if let Some(ground) = living(ground, frame.scene) {
                frame.scene.destroy(ground);
            }
        }
        Ok(())
    }

    fn on_both_sides(&self, mut start: Vec3, mut end: Vec3, scene: &mut impl Scene) -> (Vec3, Vec3) {
        let from_start = self.map_space.get_distance_to_middle(start);
        let from_end = -self.map_space.get_distance_to_middle(end);
        let mut reach = from_start;
        if from_start.abs() < from_end.abs() {
            scene.info("Extended to right side!");
            start.z -= from_end - from_start;
            reach = from_end;
        }
        end.z = (f64::from(start.z) + f64::from(reach) * 2.0) as f32;
        (start, end)
    }

    fn ground_to_drag(name: &str, frame: &mut Frame<'_, impl Scene, impl Input>) -> Thing {
        let made =
            frame.managers.resources.get_ground_object(frame.managers.levels.current_map_settings.theme, frame.scene);
        frame.scene.set_position(made, vec3(0.0, -100.0, 0.0));
        frame.scene.set_name(made, name);
        made
    }

    fn begin_drag(&mut self, frame: &mut Frame<'_, impl Scene, impl Input>) {
        let is_mirroring = frame.managers.tools.is_mirroring();
        if living(self.drag_ground_object, frame.scene).is_none() {
            let made = Self::ground_to_drag("DragGround", frame);
            frame.scene.set_active(made, true);
            self.drag_ground_object = Some(made);
        }
        if living(self.drag_ground_object_mirror, frame.scene).is_none() {
            let made = Self::ground_to_drag("DragGroundMirror", frame);
            frame.scene.set_active(made, is_mirroring);
            self.drag_ground_object_mirror = Some(made);
        }
        self.begin_drag_position = vec3(IN_FRONT, self.mouse_position.y, self.mouse_position.z);
        if self.is_snapping {
            let mouse = [self.mouse_position.z, self.mouse_position.y];
            if let Some((found, _)) = self.search_for_snappable_objects(&[mouse], frame) {
                self.begin_drag_position = vec3(IN_FRONT, found.point.y, found.point.x);
                frame.scene.info("Begin Snap!");
            }
        }
        self.end_drag_position = self.begin_drag_position;
        self.is_dragging = true;
        frame.scene.set_position(self.drag_window, self.begin_drag_position);
        frame.scene.set_local_scale(self.drag_window, Vec3::ZERO);
        frame.scene.set_active(self.drag_window, true);
        if is_mirroring {
            frame.scene.set_local_scale(self.drag_window_mirror, Vec3::ZERO);
            frame.scene.set_active(self.drag_window_mirror, true);
        }
        self.update_drag_material(frame);
        frame.scene.info("Begin Drag");
    }

    fn update_drag_material(&self, frame: &mut Frame<'_, impl Scene, impl Input>) {
        let theme = frame.managers.levels.current_map_settings.theme;
        for window in [self.drag_window, self.drag_window_mirror] {
            frame.managers.resources.update_theme_material(window, theme, frame.scene);
        }
    }

    fn place_dragged_object(
        &mut self,
        start: Vec3,
        end: Vec3,
        mirror: bool,
        frame: &mut Frame<'_, impl Scene, impl Input>,
    ) -> Done {
        let size = size_between(start, end);
        if size.y.abs() < SMALLEST_BLOCK || size.z.abs() < SMALLEST_BLOCK {
            return Ok(());
        }
        let middle = start - half_of(size);
        let own = self.place_a_block(middle, size, None, frame)?;
        let seed = generate_new_seed(frame.scene.random());
        Self::plant(own, seed, frame)?;
        if mirror {
            let seed = generate_new_seed(frame.scene.random());
            let mirrored = self.get_mirrored_position(middle, frame.scene);
            let twin = self.place_a_block(mirrored, size, Some(own), frame)?;
            Self::plant(twin, seed, frame)?;
        }
        self.generate_snap_corners_faces(frame);
        self.hear(self.on_drag.clone(), frame)
    }

    fn place_a_block(
        &mut self,
        at: Vec3,
        size: Vec3,
        mirror: Option<LevelObjectId>,
        frame: &mut Frame<'_, impl Scene, impl Input>,
    ) -> Result<LevelObjectId, EditorError> {
        let block = frame.scene.copy_at(self.selected_game_object, at, Quat::IDENTITY);
        frame.scene.set_local_scale(block, size);
        let name = frame.scene.name(self.selected_game_object);
        let levels = &mut frame.managers.levels;
        let own = levels.new_level_object(block, &name, mirror, None, frame.scene);
        let theme = levels.current_map_settings.theme;
        levels.level_object_mut(own).init_ground(&frame.managers.resources, theme, frame.scene)?;
        let actions = levels.add_new_placed_level_object(own, true, frame.scene);
        self.hear(actions, frame)?;
        Ok(own)
    }

    fn plant(own: LevelObjectId, seed: i32, frame: &mut Frame<'_, impl Scene, impl Input>) -> Done {
        let theme = frame.managers.levels.current_map_settings.theme;
        let own = frame.managers.levels.level_object_mut(own);
        own.add_vegetation_props(seed, &frame.managers.resources, theme, frame.scene)
    }
}

use sf_physics::math::{Quat, Vec3, vec3};
use sf_physics::script::dot;

use super::snapping::{SnapType, are_nearly_the_same, minus, search_for_snappable_objects};
use super::{
    Done, Flat, LevelCreator, SNAP_CONNECT_THRESHOLD, SnapAxis, SnapMask, SnapPosition, Vector2Pair, in_the_map, living,
};
use crate::error::EditorError;
use crate::frame::Frame;
use crate::input::Input;
use crate::level_manager::LevelManager;
use crate::level_tools_handler::ToolState;
use crate::scene::{Bounds, Kind, Level, Scene, Thing, in_words};

const OUT_OF_SIGHT: Vec3 = Vec3 { x: 0.0, y: -50.0, z: 0.0 };

pub fn calculate_center(thing: Thing, scene: &impl Scene) -> Vec3 {
    let is_nothing = |bounds: &Bounds| dot(bounds.size(), bounds.size()) < 9.999_999_4e-11;
    let mut bounds = Bounds::NOTHING;
    for below in scene.active_things_below(thing) {
        for kind in [Kind::Renderer, Kind::Collider] {
            for component in scene.active_components_below(below, kind) {
                let own = scene.bounds_of(component);
                if is_nothing(&bounds) {
                    bounds = own;
                } else {
                    bounds.encapsulate(&own);
                }
            }
        }
    }
    -bounds.center
}

fn enable_what_waits(things: [Thing; 2], scene: &mut impl Scene) -> Done {
    let [brush, mirror] = things.map(|thing| scene.enabled_after_a_frame(thing));
    if let Some(waits) = brush {
        scene.set_active(waits, true);
        scene.set_active(mirror.ok_or(EditorError::Gone("mirrored brush"))?, true);
    }
    Ok(())
}

impl LevelCreator {
    pub fn on_weapon_brush_changed(&mut self, frame: &mut Frame<'_, impl Scene, impl Input>) -> Done {
        if frame.managers.tools.current_tool_state() == ToolState::WeaponPlacing {
            self.take_the_selected_weapon(frame)?;
        }
        Ok(())
    }

    fn take_the_selected_weapon(&mut self, frame: &mut Frame<'_, impl Scene, impl Input>) -> Done {
        let index = frame.managers.current_selected_weapon;
        self.selected_game_object = frame.scene.weapon(index).ok_or(EditorError::NoWeapon(index))?;
        self.make_new_brush(frame)
    }

    pub(super) fn delete_brush(&self, scene: &mut impl Scene) {
        for brush in [self.brush_object, self.mirror_brush_object] {
            if let Some(brush) = living(brush, scene) {
                scene.destroy(brush);
            }
        }
    }

    pub(super) fn make_new_brush(&mut self, frame: &mut Frame<'_, impl Scene, impl Input>) -> Done {
        self.brush_offset = Vec3::ZERO;
        self.delete_brush(frame.scene);
        let scene = &mut *frame.scene;
        let rotation = scene.rotation(self.selected_game_object);
        let brush = scene.copy_at(self.selected_game_object, Vec3::ZERO, rotation);
        self.brush_object = Some(brush);
        self.brush_offset = calculate_center(brush, scene);
        destroy_the_colliders(brush, scene);
        let mirror = scene.copy(brush);
        self.mirror_brush_object = Some(mirror);
        destroy_the_colliders(mirror, scene);
        if !frame.managers.tools.is_mirroring() {
            scene.set_active(mirror, false);
        }
        enable_what_waits([brush, mirror], scene)?;
        for (thing, name) in [(brush, "BRUSHOBJECT"), (mirror, "BRUSHOBJECT_MIRROR")] {
            LevelManager::strip_object(thing, scene);
            scene.set_name(thing, name);
        }
        for thing in [brush, mirror] {
            if let Some(behaviour) = scene.special_behaviour(thing) {
                behaviour.begin();
            }
        }
        Ok(())
    }

    pub fn set_selected_game_object_from_ui(
        &mut self,
        name: &str,
        frame: &mut Frame<'_, impl Scene, impl Input>,
    ) -> Done {
        frame.scene.info(format!("SetSelectedGameMode Called From Ui: {name}"));
        self.switch_selected_game_object(name, frame)
    }

    fn switch_selected_game_object(&mut self, name: &str, frame: &mut Frame<'_, impl Scene, impl Input>) -> Done {
        let Some(found) = frame.managers.resources.get_object_by_name(name, false, frame.scene) else {
            frame.scene.log(Level::Error, format!("Could Not Find Object with name: {name}"));
            return Ok(());
        };
        frame.scene.info(format!("Switching selected gameobject to: {name}"));
        let tool = match name.to_lowercase().as_str() {
            "ground" => ToolState::Dragging,
            "weapon" => ToolState::WeaponPlacing,
            _ => ToolState::Placing,
        };
        self.set_new_tool_state(tool, frame);
        self.selected_game_object = found;
        self.make_new_brush(frame)
    }

    pub(super) fn pipette_on_cursor(&mut self, frame: &mut Frame<'_, impl Scene, impl Input>) -> Done {
        let hits = frame.scene.raycast_all(frame.scene.screen_point_to_ray(frame.input.mouse_position()));
        for hit in hits {
            let thing = frame.scene.root(hit);
            if [living(self.brush_object, frame.scene), living(self.drag_ground_object, frame.scene)]
                .contains(&Some(thing))
            {
                continue;
            }
            let full_name = frame.scene.name(thing);
            let name = full_name.replace("(Clone)", "");
            if name.contains("Gun") {
                let number = full_name.split('(').next().unwrap_or_default().replace("Gun", "");
                if let Ok(index) = number.trim().parse() {
                    self.set_new_tool_state(ToolState::WeaponPlacing, frame);
                    frame.managers.current_selected_weapon = index;
                    self.take_the_selected_weapon(frame)?;
                }
                break;
            }
            if frame.managers.resources.get_object_by_name(&name, false, frame.scene).is_some() {
                self.switch_selected_game_object(&name, frame)?;
                break;
            }
        }
        Ok(())
    }

    pub(super) fn update_mouse_position(&mut self, frame: &mut Frame<'_, impl Scene, impl Input>) -> Done {
        if let Some(hit) = Self::cast_raycast_from_mouse(frame) {
            self.mouse_position = vec3(0.0, hit.point.y, hit.point.z);
            let snaps = frame.managers.tools.is_snapping() || self.map_grid.using_grid(frame.scene);
            if snaps && self.handle_snapping(frame)? {
                return Ok(());
            }
            self.follow_the_mouse(frame);
        } else {
            for brush in [self.brush_object, self.mirror_brush_object] {
                if let Some(brush) = living(brush, frame.scene) {
                    frame.scene.set_position(brush, OUT_OF_SIGHT);
                }
            }
        }
        self.animate_the_spawn_points(frame);
        Ok(())
    }

    fn follow_the_mouse(&self, frame: &mut Frame<'_, impl Scene, impl Input>) {
        let at = self.mouse_position + self.brush_offset;
        if let Some(brush) = living(self.brush_object, frame.scene) {
            frame.scene.set_position(brush, at);
        }
        if frame.managers.tools.is_mirroring() {
            self.put_the_mirrored_brush(at, frame);
        }
    }

    fn put_the_mirrored_brush(&self, at: Vec3, frame: &mut Frame<'_, impl Scene, impl Input>) {
        let position = self.get_mirrored_position(at, frame.scene);
        let rotation: Quat = self.get_mirrored_rotation(frame.managers.tools.is_mirroring_rotation(), frame.scene);
        if let Some(mirror) = living(self.mirror_brush_object, frame.scene) {
            frame.scene.set_position(mirror, position);
            frame.scene.set_rotation(mirror, rotation);
        }
    }

    fn animate_the_spawn_points(&self, frame: &mut Frame<'_, impl Scene, impl Input>) {
        if let Some(point) = self.is_mouse_over_spawn_point(frame) {
            if !frame.scene.is_animation_playing(point) {
                frame.scene.play_the_animation(point);
                frame.scene.set_looping(point, true);
            }
            return;
        }
        self.spawn_points.iter().for_each(|point| frame.scene.set_looping(*point, false));
    }

    fn get_corners_of_brush_object(&self, frame: &Frame<'_, impl Scene, impl Input>) -> Vec<Flat> {
        let mouse = self.mouse_position;
        match frame.managers.tools.current_tool_state() {
            ToolState::Placing => {
                let brush = living(self.brush_object, frame.scene);
                brush.map_or(vec![], |brush| super::corners_of(mouse, frame.scene.lossy_scale(brush)).to_vec())
            }
            ToolState::Dragging => {
                let begin = self.begin_drag_position;
                let size = frame.scene.lossy_scale(self.drag_window);
                let own = [mouse.z, mouse.y];
                if self.is_dragging && !self.map_grid.using_grid(frame.scene) {
                    vec![own, [begin.z - size.z, begin.y], [begin.z, begin.y - size.y]]
                } else {
                    vec![own]
                }
            }
            ToolState::WeaponPlacing => vec![],
        }
    }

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
        let search =
            |corners: &[Flat]| search_for_snappable_objects(positions, corners, &faces, SNAP_CONNECT_THRESHOLD);
        if self.map_grid.using_grid(frame.scene) {
            search(&self.map_grid.grid_positions)
        } else {
            search(&self.get_valid_snap_corners(tool))
        }
    }

    fn has_reached_snap_threshold(&mut self) -> Result<bool, EditorError> {
        self.current_snap_position.has_reached_threshold(self.mouse_position, self.snap_break_threshold)
    }

    fn begin_snap(&mut self, position: SnapPosition, frame: &mut Frame<'_, impl Scene, impl Input>) {
        self.is_snapping = true;
        self.current_snap_position = position;
        if let Some(brush) = living(self.brush_object, frame.scene) {
            frame.scene.set_position(brush, position.point);
        }
    }

    fn begin_snap_of_a_drag(
        &mut self,
        point: Vec3,
        axis: SnapAxis,
        frame: &mut Frame<'_, impl Scene, impl Input>,
    ) -> Done {
        self.begin_snap(SnapPosition::with_axis(point, axis), frame);
        if self.is_dragging {
            self.end_drag_position = self.current_snap_position.point;
            self.update_drag(frame)?;
        }
        Ok(())
    }

    pub(super) fn end_snap(&mut self, frame: &mut Frame<'_, impl Scene, impl Input>) -> Done {
        self.is_snapping = false;
        self.update_drag(frame)
    }

    fn stays_snapped(&mut self, frame: &mut Frame<'_, impl Scene, impl Input>) -> Result<bool, EditorError> {
        if self.has_reached_snap_threshold()? {
            self.end_snap(frame)?;
            return Ok(false);
        }
        let mut finds_a_corner = false;
        if let Some(brush) = living(self.brush_object, frame.scene) {
            frame.scene.set_position(brush, self.current_snap_position.point);
            let positions = self.get_corners_of_brush_object(frame);
            let found = self.search_for_snappable_objects(&positions, frame);
            let is_a_corner = found.is_some_and(|(position, _)| position.kind == SnapType::Corner);
            if is_a_corner && self.current_snap_position.kind == SnapType::Face {
                self.end_snap(frame)?;
                finds_a_corner = true;
            }
        }
        if frame.managers.tools.is_mirroring() && living(self.mirror_brush_object, frame.scene).is_some() {
            self.put_the_mirrored_brush(self.current_snap_position.point, frame);
        }
        Ok(!finds_a_corner)
    }

    fn handle_snapping(&mut self, frame: &mut Frame<'_, impl Scene, impl Input>) -> Result<bool, EditorError> {
        if self.is_snapping && !self.map_grid.using_grid(frame.scene) && self.stays_snapped(frame)? {
            return Ok(true);
        }
        if frame.managers.tools.is_mirroring()
            && let Some(mirror) = living(self.mirror_brush_object, frame.scene)
        {
            let position = self.get_mirrored_position(self.current_snap_position.point, frame.scene);
            frame.scene.set_position(mirror, position);
        }
        let positions = self.get_corners_of_brush_object(frame);
        let Some((mut found, argument)) = self.search_for_snappable_objects(&positions, frame) else {
            return Ok(false);
        };
        let to = [found.point.x, found.point.y];
        if self.is_dragging {
            let (point, axis) = self.snap_of_a_drag(positions[0], to, argument, frame.scene);
            self.begin_snap_of_a_drag(point, axis, frame)?;
        } else {
            let away = self.mouse_position - in_the_map(argument);
            found.set_new_point(in_the_map(to) + away);
            found.set_new_diff(away);
            self.begin_snap(found, frame);
        }
        frame.scene.info(format!("BeginSnap: {}", in_words(self.current_snap_position.point)));
        Ok(true)
    }

    fn snap_of_a_drag(&self, mouse: Flat, to: Flat, argument: Flat, scene: &impl Scene) -> (Vec3, SnapAxis) {
        if are_nearly_the_same(argument, mouse) || self.map_grid.using_grid(scene) {
            (in_the_map(to), SnapAxis::Both)
        } else if minus(mouse, to)[0].abs() <= SNAP_CONNECT_THRESHOLD {
            (in_the_map([to[0], mouse[1]]), SnapAxis::XAxis)
        } else {
            (in_the_map([mouse[0], to[1]]), SnapAxis::YAxis)
        }
    }
}

fn is_valid(mask: SnapMask, tool: ToolState) -> bool {
    let own = if tool == ToolState::Dragging { SnapMask::Drag } else { SnapMask::Corner };
    mask == own || mask == SnapMask::None
}

fn destroy_the_colliders(thing: Thing, scene: &mut impl Scene) {
    for collider in scene.active_components_below(thing, Kind::Collider) {
        scene.destroy_a_component(collider);
    }
}

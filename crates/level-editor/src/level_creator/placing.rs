use sf_physics::math::{Quat, Vec3, vec3};

use super::{Done, LevelCreator, living, moved};
use crate::error::EditorError;
use crate::frame::Frame;
use crate::input::Input;
use crate::level_manager::LevelManager;
use crate::level_object::LevelObjectId;
use crate::scene::{Scene, Thing};

const FAR_IN_FRONT: f32 = -15.0;

impl LevelCreator {
    pub(super) fn place_object(&mut self, frame: &mut Frame<'_, impl Scene, impl Input>) -> Done {
        if !Self::holds_place(frame) || Self::is_outside(frame) {
            return Ok(());
        }
        let Some(brush) = living(self.brush_object, frame.scene) else { return Ok(()) };
        let is_mirroring = frame.managers.tools.is_mirroring();
        if Self::is_gameobject_overlapping(brush, None, frame) {
            return Ok(());
        }
        let mirror = living(self.mirror_brush_object, frame.scene).ok_or(EditorError::Gone("mirrored brush"));
        if is_mirroring && Self::is_gameobject_overlapping(mirror.clone()?, None, frame) {
            return Ok(());
        }
        let (position, rotation) = (frame.scene.position(brush), frame.scene.rotation(brush));
        let own = self.place_a_copy(position, rotation, None, frame)?;
        if is_mirroring {
            let (mirrored, mirror) = (self.get_mirrored_position(position, frame.scene), mirror?);
            if frame.scene.is_active_in_hierarchy(mirror) {
                self.place_a_copy(mirrored, frame.scene.rotation(mirror), Some(own), frame)?;
            }
        }
        self.generate_snap_corners_faces(frame);
        self.hear(self.on_place.clone(), frame)
    }

    fn place_a_copy(
        &mut self,
        at: Vec3,
        rotation: Quat,
        mirror: Option<LevelObjectId>,
        frame: &mut Frame<'_, impl Scene, impl Input>,
    ) -> Result<LevelObjectId, EditorError> {
        let thing = frame.scene.copy_at(self.selected_game_object, at, rotation);
        let name = frame.scene.name(self.selected_game_object);
        let levels = &mut frame.managers.levels;
        let own = levels.new_level_object(thing, &name, mirror, None, frame.scene);
        if let Some(waits) = frame.scene.enabled_after_a_frame(thing) {
            frame.scene.set_active(waits, true);
        }
        let actions = levels.add_new_placed_level_object(own, true, frame.scene);
        self.hear(actions, frame)?;
        Ok(own)
    }

    pub(super) fn place_weapon(&mut self, frame: &mut Frame<'_, impl Scene, impl Input>) -> Done {
        if !frame.managers.inputs.did_click_place(frame.input) || Self::is_outside(frame) {
            return Ok(());
        }
        let Some(brush) = living(self.brush_object, frame.scene) else { return Ok(()) };
        let (position, rotation) = (frame.scene.position(brush), frame.scene.rotation(brush));
        let index = frame.managers.current_selected_weapon;
        let weapon = frame.scene.weapon(index).ok_or(EditorError::NoWeapon(index))?;
        let gun = frame.scene.copy_at(weapon, position, rotation);
        LevelManager::strip_object(gun, frame.scene);
        let own = frame.managers.levels.new_weapon_object(gun, index, None, frame.scene);
        let actions = frame.managers.levels.add_new_placed_level_weapon_object(own);
        self.hear(actions, frame)?;
        if frame.managers.tools.is_mirroring() {
            let mirrored = self.get_mirrored_position(position, frame.scene);
            let mirror = living(self.mirror_brush_object, frame.scene).ok_or(EditorError::Gone("mirrored brush"))?;
            let rotation = frame.scene.rotation(mirror);
            let gun = frame.scene.copy_at(weapon, mirrored, rotation);
            LevelManager::strip_object(gun, frame.scene);
            let twin = frame.managers.levels.new_weapon_object(gun, index, Some(own), frame.scene);
            let actions = frame.managers.levels.add_new_placed_level_weapon_object(twin);
            self.hear(actions, frame)?;
        }
        Ok(())
    }

    pub(super) fn is_gameobject_overlapping(
        thing: Thing,
        ignores: Option<Thing>,
        frame: &mut Frame<'_, impl Scene, impl Input>,
    ) -> bool {
        const NEARLY_A_HALF: f32 = 2.1;
        let (position, size) = (frame.scene.position(thing), frame.scene.lossy_scale(thing));
        let [low, high] = [-NEARLY_A_HALF, NEARLY_A_HALF].map(|share| moved(position.y, size.y, share));
        let [left, right] = [-NEARLY_A_HALF, NEARLY_A_HALF].map(|share| moved(position.z, size.z, share));
        let around = [[position.y, position.z], [high, left], [high, right], [low, left], [low, right]];
        around.into_iter().any(|[y, z]| Self::check_ray_for_overlapper(vec3(0.0, y, z), ignores, frame))
            || Self::check_box_ray_for_overlapper(position, size * 0.95, ignores, frame)
    }

    fn check_ray_for_overlapper(
        at: Vec3,
        ignores: Option<Thing>,
        frame: &mut Frame<'_, impl Scene, impl Input>,
    ) -> bool {
        let on_the_screen = frame.scene.world_to_screen_point(at);
        for hit in frame.scene.raycast_all(frame.scene.screen_point_to_ray(on_the_screen)) {
            let thing = frame.scene.root(hit);
            if Some(thing) != ignores && frame.managers.levels.contains_object(thing) {
                frame.scene.info("Overlaping with: ");
                return true;
            }
        }
        false
    }

    fn check_box_ray_for_overlapper(
        at: Vec3,
        size: Vec3,
        ignores: Option<Thing>,
        frame: &mut Frame<'_, impl Scene, impl Input>,
    ) -> bool {
        for hit in Self::cast_box_cast(at, size, frame.scene) {
            let thing = frame.scene.root(hit);
            if Some(thing) == ignores {
                continue;
            }
            if frame.managers.levels.contains_object(thing) {
                frame.scene.info("Overlaping with: ");
                return true;
            }
            let name = frame.scene.name(hit);
            frame.scene.info(format!("HItting with box cast: {name}"));
        }
        false
    }

    fn cast_box_cast(middle: Vec3, size: Vec3, scene: &impl Scene) -> Vec<Thing> {
        let ray = scene.screen_point_to_ray(scene.world_to_screen_point(middle));
        let half = vec3(size.x / 2.0, size.y / 2.0, size.z / 2.0);
        scene.box_cast_all(vec3(FAR_IN_FRONT, middle.y, middle.z), half, ray.direction)
    }

    pub(super) fn delete_object(&mut self, frame: &mut Frame<'_, impl Scene, impl Input>) -> Done {
        if !frame.managers.inputs.is_holding_delete(frame.input) {
            return Ok(());
        }
        let Some(hit) = Self::cast_raycast_from_mouse(frame) else { return Ok(()) };
        let thing = frame.scene.root(hit.thing);
        let is_removed = frame.managers.levels.remove_placed_level_object(thing, frame.scene);
        self.generate_snap_corners_faces(frame);
        if is_removed { self.hear(self.on_remove.clone(), frame) } else { Ok(()) }
    }
}

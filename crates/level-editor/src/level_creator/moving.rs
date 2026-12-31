use sf_physics::math::{Vec3, vec3};

use super::{LevelCreator, living};
use crate::frame::Frame;
use crate::input::Input;
use crate::scene::{Scene, Thing};

#[derive(Clone, Copy, Debug)]
pub struct Moving {
    thing: Thing,
    new_position: Vec3,
    can_flip_or_rotate: bool,
    is_placed_object: bool,
    prevents_blockable_positions: bool,
    has_just_begun: bool,
}

impl LevelCreator {
    pub(super) fn didhit_spawn_point(&mut self, frame: &mut Frame<'_, impl Scene, impl Input>) -> bool {
        let hit = self.is_mouse_over_spawn_point(frame);
        if let Some(point) = hit {
            self.begin_move_transform(point, [false; 3], frame);
        }
        hit.is_some()
    }

    pub(super) fn did_hit_placeable(&mut self, frame: &mut Frame<'_, impl Scene, impl Input>) -> bool {
        if !self.allow_drag_placed_objects {
            return false;
        }
        let Some(hit) = Self::cast_raycast_from_mouse(frame) else { return false };
        let thing = frame.scene.root(hit.thing);
        let name = frame.scene.name(thing).replace("(Clone)", "");
        let is_known = frame.managers.resources.get_object_by_name(&name, false, frame.scene).is_some();
        if !is_known && !name.contains("Gun") {
            return false;
        }
        let is_ground = name.contains("GROUND");
        self.begin_move_transform(thing, [is_known && !is_ground, true, !is_ground], frame);
        true
    }

    fn begin_move_transform(
        &mut self,
        thing: Thing,
        [can_flip_or_rotate, is_placed_object, prevents_blockable_positions]: [bool; 3],
        frame: &mut Frame<'_, impl Scene, impl Input>,
    ) {
        self.delete_brush(frame.scene);
        self.move_object_offset = frame.scene.position(thing) - self.mouse_position;
        self.move_object_offset.x = 0.0;
        let new_position = self.in_front_of_the_mouse();
        let own = Moving {
            thing,
            new_position,
            can_flip_or_rotate,
            is_placed_object,
            prevents_blockable_positions,
            has_just_begun: true,
        };
        let own = self.move_it(own, frame);
        self.moving.push(own);
    }

    fn in_front_of_the_mouse(&self) -> Vec3 {
        vec3(-1.0, self.mouse_position.y, self.mouse_position.z)
    }

    fn move_it(&mut self, mut own: Moving, frame: &mut Frame<'_, impl Scene, impl Input>) -> Moving {
        if own.can_flip_or_rotate {
            self.handle_flip_or_rotate_dragged_object(own.thing, frame);
        }
        frame.scene.set_position(own.thing, own.new_position + self.move_object_offset);
        if !Self::is_outside(frame) {
            own.new_position = self.in_front_of_the_mouse();
        }
        own
    }

    pub fn run_the_coroutines(&mut self, frame: &mut Frame<'_, impl Scene, impl Input>) {
        let (begun, moving): (Vec<_>, Vec<_>) =
            std::mem::take(&mut self.moving).into_iter().partition(|own| own.has_just_begun);
        self.moving = begun;
        self.moving.iter_mut().for_each(|own| own.has_just_begun = false);
        for own in moving {
            if living(Some(own.thing), frame.scene).is_none() {
                continue;
            }
            let goes_on = Self::holds_place(frame)
                || own.prevents_blockable_positions
                    && Self::is_gameobject_overlapping(own.thing, Some(own.thing), frame);
            if goes_on {
                let own = self.move_it(own, frame);
                self.moving.push(own);
            } else if own.is_placed_object {
                frame.managers.levels.update_placed_object(own.thing, frame.scene);
            }
        }
    }

    fn handle_flip_or_rotate_dragged_object(&mut self, thing: Thing, frame: &mut Frame<'_, impl Scene, impl Input>) {
        if frame.scene.name(thing).to_lowercase().contains("gun") {
            return;
        }
        if let Ok(Some(degrees)) = Self::wanted_turn(Some(thing), frame) {
            self.move_object_offset = Vec3::ZERO;
            frame.scene.rotate(thing, degrees);
        }
    }
}

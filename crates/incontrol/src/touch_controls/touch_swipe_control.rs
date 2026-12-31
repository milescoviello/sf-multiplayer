use std::rc::Rc;

use sf_physics::math::Vec3;
use sf_physics::script::{direction, length};

use crate::touch_controls::touch_control::{
    About, Behaviour, commit_analog, commit_button, snap_to, submit_analog_value, submit_button_state,
};
use crate::touch_controls::{Gizmos, YELLOW, change};
use crate::{
    AnalogTarget, ButtonTarget, InputDevice, Place, Rect, SnapAngles, Tick, TouchReference, TouchUnitType, TouchView,
    Vector2,
};

#[derive(Debug)]
pub struct TouchSwipeControl {
    area_unit_type: TouchUnitType,
    active_area: Rect,
    pub sensitivity: f32,
    pub target: AnalogTarget,
    pub snap_angles: SnapAngles,
    pub up_target: ButtonTarget,
    pub down_target: ButtonTarget,
    pub left_target: ButtonTarget,
    pub right_target: ButtonTarget,
    pub tap_target: ButtonTarget,
    pub one_swipe_per_touch: bool,
    world_active_area: Rect,
    current_vector: Vec3,
    began_position: Vec3,
    last_position: Vec3,
    current_touch: Option<TouchReference>,
    fire_button_target: bool,
    next_button_target: ButtonTarget,
    last_button_target: ButtonTarget,
    dirty: bool,
}

impl Default for TouchSwipeControl {
    fn default() -> Self {
        Self {
            area_unit_type: TouchUnitType::Percent,
            active_area: Rect::new(25.0, 25.0, 50.0, 50.0),
            sensitivity: 0.1,
            target: AnalogTarget::None,
            snap_angles: SnapAngles::None,
            up_target: ButtonTarget::None,
            down_target: ButtonTarget::None,
            left_target: ButtonTarget::None,
            right_target: ButtonTarget::None,
            tap_target: ButtonTarget::None,
            one_swipe_per_touch: false,
            world_active_area: Rect::default(),
            current_vector: Vec3::ZERO,
            began_position: Vec3::ZERO,
            last_position: Vec3::ZERO,
            current_touch: None,
            fire_button_target: false,
            next_button_target: ButtonTarget::None,
            last_button_target: ButtonTarget::None,
            dirty: false,
        }
    }
}

impl TouchSwipeControl {
    pub fn active_area(&self) -> Rect {
        self.active_area
    }

    pub fn set_active_area(&mut self, value: Rect) {
        change(&mut self.active_area, value, |a, b| a == b, &mut self.dirty);
    }

    pub fn area_unit_type(&self) -> TouchUnitType {
        self.area_unit_type
    }

    pub fn set_area_unit_type(&mut self, value: TouchUnitType) {
        change(&mut self.area_unit_type, value, |a, b| a == b, &mut self.dirty);
    }

    fn is_current(&self, touch: &TouchReference) -> bool {
        self.current_touch.as_ref().is_some_and(|current| Rc::ptr_eq(current, touch))
    }

    fn button_targets(&self) -> [ButtonTarget; 5] {
        [self.up_target, self.down_target, self.left_target, self.right_target, self.tap_target]
    }

    fn get_button_target_for_vector(&self, vector: Vector2, view: &TouchView) -> ButtonTarget {
        let vector = Vector2::from(snap_to(vector, SnapAngles::Four, view));
        let targets = [
            ([0.0, 1.0], self.up_target),
            ([1.0, 0.0], self.right_target),
            ([0.0, -1.0], self.down_target),
            ([-1.0, 0.0], self.left_target),
        ];
        let found = targets.into_iter().find(|([x, y], _)| vector.is_the_same_as(Vector2 { x: *x, y: *y }));
        found.map_or(ButtonTarget::None, |(_, target)| target)
    }
}

impl Behaviour for TouchSwipeControl {
    fn create_control(&mut self, _: &mut Place, _: &TouchView) {}

    fn destroy_control(&mut self, place: &Place, view: &TouchView) {
        if let Some(touch) = self.current_touch.clone() {
            self.touch_ended(&touch, place, view);
        }
    }

    fn configure_control(&mut self, _: &mut Place, view: &TouchView) {
        self.world_active_area = view.convert_rect_to_world(self.active_area, self.area_unit_type);
    }

    fn update(&mut self, place: &mut Place, view: &TouchView) {
        if self.dirty {
            self.configure_control(place, view);
            self.dirty = false;
        }
    }

    fn submit_control_state(&mut self, about: &About, device: &mut InputDevice, tick: Tick) {
        let vector = snap_to(self.current_vector.into(), self.snap_angles, about.view);
        submit_analog_value(device, self.target, vector.into(), [0.0, 1.0], tick);
        for target in self.button_targets() {
            submit_button_state(device, target, self.fire_button_target && self.next_button_target == target, tick);
        }
        if self.fire_button_target && self.next_button_target != ButtonTarget::None {
            self.fire_button_target = !self.one_swipe_per_touch;
            self.last_button_target = self.next_button_target;
            self.next_button_target = ButtonTarget::None;
        }
    }

    fn commit_control_state(&mut self, device: &mut InputDevice, tick: Tick) {
        commit_analog(device, self.target, tick);
        for target in self.button_targets() {
            commit_button(device, target, tick);
        }
    }

    fn touch_began(&mut self, touch: &TouchReference, _: &Place, view: &TouchView) {
        if self.current_touch.is_some() {
            return;
        }
        self.began_position = view.screen_to_world_point(touch.borrow().position);
        if self.world_active_area.contains(self.began_position.into()) {
            self.last_position = self.began_position;
            self.current_touch = Some(Rc::clone(touch));
            self.current_vector = Vec3::ZERO;
            self.fire_button_target = true;
            self.next_button_target = ButtonTarget::None;
            self.last_button_target = ButtonTarget::None;
        }
    }

    fn touch_moved(&mut self, touch: &TouchReference, _: &Place, view: &TouchView) {
        if !self.is_current(touch) {
            return;
        }
        let position = view.screen_to_world_point(touch.borrow().position);
        let way = position - self.last_position;
        if length(way) >= self.sensitivity {
            self.last_position = position;
            self.current_vector = direction(way);
            let target = self.get_button_target_for_vector(self.current_vector.into(), view);
            if self.fire_button_target && target != self.last_button_target {
                self.next_button_target = target;
            }
        }
    }

    fn touch_ended(&mut self, touch: &TouchReference, _: &Place, view: &TouchView) {
        if !self.is_current(touch) {
            return;
        }
        self.current_touch = None;
        self.current_vector = Vec3::ZERO;
        let position = view.screen_to_world_point(touch.borrow().position);
        self.fire_button_target = length(self.began_position - position) < self.sensitivity;
        self.next_button_target = if self.fire_button_target { self.tap_target } else { ButtonTarget::None };
        self.last_button_target = ButtonTarget::None;
    }

    fn draw_gizmos(&self, _: &Place, gizmos: &mut Gizmos) {
        gizmos.color = YELLOW;
        gizmos.draw_rect_gizmo(self.world_active_area);
    }
}

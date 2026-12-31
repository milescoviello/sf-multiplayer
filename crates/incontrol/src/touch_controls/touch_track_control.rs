use std::rc::Rc;

use sf_physics::math::Vec3;
use sf_physics::script::length;

use crate::touch_controls::touch_control::{
    About, Behaviour, commit_analog, commit_button, submit_button_state, submit_raw_analog_value,
};
use crate::touch_controls::{Gizmos, YELLOW, change};
use crate::{AnalogTarget, ButtonTarget, InputDevice, Place, Rect, Tick, TouchReference, TouchUnitType, TouchView};

#[derive(Debug)]
pub struct TouchTrackControl {
    area_unit_type: TouchUnitType,
    active_area: Rect,
    pub target: AnalogTarget,
    pub scale: f32,
    pub tap_target: ButtonTarget,
    pub max_tap_duration: f32,
    pub max_tap_movement: f32,
    world_active_area: Rect,
    last_position: Vec3,
    this_position: Vec3,
    current_touch: Option<TouchReference>,
    dirty: bool,
    fire_button_target: bool,
    began_time: f32,
    began_position: Vec3,
}

impl Default for TouchTrackControl {
    fn default() -> Self {
        Self {
            area_unit_type: TouchUnitType::Percent,
            active_area: Rect::new(25.0, 25.0, 50.0, 50.0),
            target: AnalogTarget::LeftStick,
            scale: 1.0,
            tap_target: ButtonTarget::None,
            max_tap_duration: 0.5,
            max_tap_movement: 1.0,
            world_active_area: Rect::default(),
            last_position: Vec3::ZERO,
            this_position: Vec3::ZERO,
            current_touch: None,
            dirty: false,
            fire_button_target: false,
            began_time: 0.0,
            began_position: Vec3::ZERO,
        }
    }
}

impl TouchTrackControl {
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

    pub fn on_validate(&mut self) {
        if self.max_tap_duration < 0.0 {
            self.max_tap_duration = 0.0;
        }
    }

    fn is_current(&self, touch: &TouchReference) -> bool {
        self.current_touch.as_ref().is_some_and(|current| Rc::ptr_eq(current, touch))
    }
}

fn place_in_percent(touch: &TouchReference, view: &TouchView) -> Vec3 {
    view.screen_to_view_point(touch.borrow().position.times(100.0))
}

impl Behaviour for TouchTrackControl {
    fn create_control(&mut self, place: &mut Place, view: &TouchView) {
        self.configure_control(place, view);
    }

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

    fn submit_control_state(&mut self, _: &About, device: &mut InputDevice, tick: Tick) {
        let way = self.this_position - self.last_position;
        submit_raw_analog_value(device, self.target, (way * self.scale).into(), tick);
        self.last_position = self.this_position;
        submit_button_state(device, self.tap_target, self.fire_button_target, tick);
        self.fire_button_target = false;
    }

    fn commit_control_state(&mut self, device: &mut InputDevice, tick: Tick) {
        commit_analog(device, self.target, tick);
        commit_button(device, self.tap_target, tick);
    }

    fn touch_began(&mut self, touch: &TouchReference, _: &Place, view: &TouchView) {
        if self.current_touch.is_some() {
            return;
        }
        self.began_position = view.screen_to_world_point(touch.borrow().position);
        if self.world_active_area.contains(self.began_position.into()) {
            self.this_position = place_in_percent(touch, view);
            self.last_position = self.this_position;
            self.current_touch = Some(Rc::clone(touch));
            self.began_time = view.realtime_since_startup;
        }
    }

    fn touch_moved(&mut self, touch: &TouchReference, _: &Place, view: &TouchView) {
        if self.is_current(touch) {
            self.this_position = place_in_percent(touch, view);
        }
    }

    fn touch_ended(&mut self, touch: &TouchReference, _: &Place, view: &TouchView) {
        if !self.is_current(touch) {
            return;
        }
        let way = view.screen_to_world_point(touch.borrow().position) - self.began_position;
        let duration = view.realtime_since_startup - self.began_time;
        if length(way) <= self.max_tap_movement
            && duration <= self.max_tap_duration
            && self.tap_target != ButtonTarget::None
        {
            self.fire_button_target = true;
        }
        self.this_position = Vec3::ZERO;
        self.last_position = Vec3::ZERO;
        self.current_touch = None;
    }

    fn draw_gizmos(&self, _: &Place, gizmos: &mut Gizmos) {
        gizmos.color = YELLOW;
        gizmos.draw_rect_gizmo(self.world_active_area);
    }
}

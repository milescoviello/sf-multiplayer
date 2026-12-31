use std::rc::Rc;

use sf_physics::math::Vec3;

use crate::touch_controls::touch_control::{
    About, Behaviour, commit_button, offset_to_world_position, submit_button_state, submit_button_value,
};
use crate::touch_controls::{Gizmos, YELLOW, change};
use crate::utility::max;
use crate::{
    ButtonTarget, InputDevice, Place, Tick, TouchControlAnchor, TouchReference, TouchSprite, TouchUnitType, TouchView,
    Vector2,
};

#[derive(Debug)]
pub struct TouchButtonControl {
    anchor: TouchControlAnchor,
    offset_unit_type: TouchUnitType,
    offset: Vector2,
    pub lock_aspect_ratio: bool,
    pub target: ButtonTarget,
    pub allow_slide_toggle: bool,
    pub toggle_on_leave: bool,
    pub pressure_sensitive: bool,
    pub button: TouchSprite,
    button_state: bool,
    current_touch: Option<TouchReference>,
    dirty: bool,
}

impl Default for TouchButtonControl {
    fn default() -> Self {
        Self {
            anchor: TouchControlAnchor::BottomRight,
            offset_unit_type: TouchUnitType::Percent,
            offset: Vector2 { x: -10.0, y: 10.0 },
            lock_aspect_ratio: true,
            target: ButtonTarget::Action1,
            allow_slide_toggle: true,
            toggle_on_leave: false,
            pressure_sensitive: false,
            button: TouchSprite::with_size(15.0),
            button_state: false,
            current_touch: None,
            dirty: false,
        }
    }
}

impl TouchButtonControl {
    fn set_button_state(&mut self, value: bool) {
        if self.button_state != value {
            self.button_state = value;
            self.button.set_state(value);
        }
    }

    pub fn button_position(&self, place: &Place) -> Vec3 {
        if self.button.ready { self.button.position(place) } else { place.position }
    }

    pub fn set_button_position(&mut self, value: Vec3, place: &Place) {
        if self.button.ready {
            self.button.set_position(value, place);
        }
    }

    pub fn anchor(&self) -> TouchControlAnchor {
        self.anchor
    }

    pub fn set_anchor(&mut self, value: TouchControlAnchor) {
        change(&mut self.anchor, value, |a, b| a == b, &mut self.dirty);
    }

    pub fn offset(&self) -> Vector2 {
        self.offset
    }

    pub fn set_offset(&mut self, value: Vector2) {
        change(&mut self.offset, value, Vector2::is_the_same_as, &mut self.dirty);
    }

    pub fn offset_unit_type(&self) -> TouchUnitType {
        self.offset_unit_type
    }

    pub fn set_offset_unit_type(&mut self, value: TouchUnitType) {
        change(&mut self.offset_unit_type, value, |a, b| a == b, &mut self.dirty);
    }

    fn is_current(&self, touch: &TouchReference) -> bool {
        self.current_touch.as_ref().is_some_and(|current| Rc::ptr_eq(current, touch))
    }

    fn pressure(&self, about: &About) -> f32 {
        if let Some(touch) = &self.current_touch {
            return touch.borrow().normalized_pressure();
        }
        let slides = about.touches.iter().filter(|_| self.allow_slide_toggle).map(|touch| touch.borrow());
        let on_the_button = slides.filter(|touch| self.button.contains_touch(touch, about.place, about.view));
        on_the_button.fold(0.0, |most, touch| max(most, touch.normalized_pressure()))
    }
}

impl Behaviour for TouchButtonControl {
    fn create_control(&mut self, place: &mut Place, _: &TouchView) {
        self.button.create("Button", place, 1000);
    }

    fn destroy_control(&mut self, place: &Place, view: &TouchView) {
        self.button.delete();
        if let Some(touch) = self.current_touch.clone() {
            self.touch_ended(&touch, place, view);
        }
    }

    fn configure_control(&mut self, place: &mut Place, view: &TouchView) {
        let Self { anchor, offset, offset_unit_type, lock_aspect_ratio, .. } = *self;
        place.position = offset_to_world_position(anchor, offset, offset_unit_type, lock_aspect_ratio, view);
        self.button.update(true, view);
    }

    fn update(&mut self, place: &mut Place, view: &TouchView) {
        if self.dirty {
            self.configure_control(place, view);
            self.dirty = false;
        } else {
            self.button.update(false, view);
        }
    }

    fn submit_control_state(&mut self, about: &About, device: &mut InputDevice, tick: Tick) {
        if self.pressure_sensitive {
            let pressure = self.pressure(about);
            self.set_button_state(pressure > 0.0);
            submit_button_value(device, self.target, pressure, tick);
            return;
        }
        if self.current_touch.is_none() && self.allow_slide_toggle {
            self.set_button_state(false);
            for touch in about.touches {
                let state = self.button_state || self.button.contains_touch(&touch.borrow(), about.place, about.view);
                self.set_button_state(state);
            }
        }
        submit_button_state(device, self.target, self.button_state, tick);
    }

    fn commit_control_state(&mut self, device: &mut InputDevice, tick: Tick) {
        commit_button(device, self.target, tick);
    }

    fn touch_began(&mut self, touch: &TouchReference, place: &Place, view: &TouchView) {
        if self.current_touch.is_none() && self.button.contains_touch(&touch.borrow(), place, view) {
            self.set_button_state(true);
            self.current_touch = Some(Rc::clone(touch));
        }
    }

    fn touch_moved(&mut self, touch: &TouchReference, place: &Place, view: &TouchView) {
        if self.is_current(touch) && self.toggle_on_leave && !self.button.contains_touch(&touch.borrow(), place, view) {
            self.set_button_state(false);
            self.current_touch = None;
        }
    }

    fn touch_ended(&mut self, touch: &TouchReference, _: &Place, _: &TouchView) {
        if self.is_current(touch) {
            self.set_button_state(false);
            self.current_touch = None;
        }
    }

    fn draw_gizmos(&self, place: &Place, gizmos: &mut Gizmos) {
        self.button.draw_gizmos(self.button_position(place), YELLOW, gizmos);
    }

    fn end_the_frame(&mut self) {
        self.button.end_the_frame();
    }
}

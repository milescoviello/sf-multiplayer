use std::rc::Rc;

use sf_maps::{Curve, Key};
use sf_physics::math::Vec3;
use sf_physics::script::{clamp, direction, length};

use crate::touch_controls::touch_control::{
    About, Behaviour, commit_analog, offset_to_world_position, snap_to, submit_analog_value,
};
use crate::touch_controls::{GREEN, Gizmos, RED, YELLOW, are_the_same, change, move_towards};
use crate::utility::{is_zero, sign};
use crate::{
    AnalogTarget, InputDevice, Place, Rect, SnapAngles, Tick, TouchControlAnchor, TouchReference, TouchSprite,
    TouchUnitType, TouchView, Vector2,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum LockAxis {
    #[default]
    None,
    Horizontal,
    Vertical,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum DragAxis {
    #[default]
    Both,
    Horizontal,
    Vertical,
}

#[derive(Debug)]
pub struct TouchStickControl {
    anchor: TouchControlAnchor,
    offset_unit_type: TouchUnitType,
    offset: Vector2,
    area_unit_type: TouchUnitType,
    active_area: Rect,
    pub target: AnalogTarget,
    pub snap_angles: SnapAngles,
    pub lock_to_axis: LockAxis,
    pub lower_dead_zone: f32,
    pub upper_dead_zone: f32,
    pub input_curve: Curve,
    pub allow_dragging: bool,
    pub allow_dragging_axis: DragAxis,
    pub snap_to_initial_touch: bool,
    pub reset_when_done: bool,
    pub reset_duration: f32,
    pub ring: TouchSprite,
    pub knob: TouchSprite,
    pub knob_range: f32,
    reset_position: Vec3,
    began_position: Vec3,
    ring_reset_speed: f32,
    knob_reset_speed: f32,
    world_active_area: Rect,
    world_knob_range: f32,
    value: Vec3,
    current_touch: Option<TouchReference>,
    dirty: bool,
}

impl Default for TouchStickControl {
    fn default() -> Self {
        let on_the_line = |at| Key { time: at, value: at, slope_in: 1.0, slope_out: 1.0 };
        Self {
            anchor: TouchControlAnchor::BottomLeft,
            offset_unit_type: TouchUnitType::Percent,
            offset: Vector2 { x: 20.0, y: 20.0 },
            area_unit_type: TouchUnitType::Percent,
            active_area: Rect::new(0.0, 0.0, 50.0, 100.0),
            target: AnalogTarget::LeftStick,
            snap_angles: SnapAngles::None,
            lock_to_axis: LockAxis::None,
            lower_dead_zone: 0.1,
            upper_dead_zone: 0.9,
            input_curve: Curve { keys: vec![on_the_line(0.0), on_the_line(1.0)] },
            allow_dragging: false,
            allow_dragging_axis: DragAxis::Both,
            snap_to_initial_touch: true,
            reset_when_done: true,
            reset_duration: 0.1,
            ring: TouchSprite::with_size(20.0),
            knob: TouchSprite::with_size(10.0),
            knob_range: 7.5,
            reset_position: Vec3::ZERO,
            began_position: Vec3::ZERO,
            ring_reset_speed: 0.0,
            knob_reset_speed: 0.0,
            world_active_area: Rect::default(),
            world_knob_range: 0.0,
            value: Vec3::ZERO,
            current_touch: None,
            dirty: false,
        }
    }
}

impl TouchStickControl {
    pub fn is_active(&self) -> bool {
        self.current_touch.is_some()
    }

    pub fn is_not_active(&self) -> bool {
        self.current_touch.is_none()
    }

    pub fn ring_position(&self, place: &Place) -> Vec3 {
        if self.ring.ready { self.ring.position(place) } else { place.position }
    }

    pub fn set_ring_position(&mut self, value: Vec3, place: &Place) {
        if self.ring.ready {
            self.ring.set_position(value, place);
        }
    }

    pub fn knob_position(&self, place: &Place) -> Vec3 {
        if self.knob.ready { self.knob.position(place) } else { place.position }
    }

    pub fn set_knob_position(&mut self, value: Vec3, place: &Place) {
        if self.knob.ready {
            self.knob.set_position(value, place);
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

    fn go_back(&mut self, place: &Place, view: &TouchView) {
        if self.reset_when_done && !are_the_same(self.knob_position(place), self.reset_position) {
            let away = self.knob_position(place) - self.ring_position(place);
            let step = self.ring_reset_speed * view.delta_time;
            self.set_ring_position(move_towards(self.ring_position(place), self.reset_position, step), place);
            self.set_knob_position(self.ring_position(place) + away, place);
        }
        if !are_the_same(self.knob_position(place), self.ring_position(place)) {
            let step = self.knob_reset_speed * view.delta_time;
            let knob = move_towards(self.knob_position(place), self.ring_position(place), step);
            self.set_knob_position(knob, place);
        }
    }

    fn drag_along(&mut self, magnitude: f32, normalized: Vec3, place: &Place) {
        let mut beyond = magnitude - self.world_knob_range;
        if beyond < 0.0 {
            beyond = 0.0;
        }
        let mut way = normalized * beyond;
        match self.allow_dragging_axis {
            DragAxis::Horizontal => way.y = 0.0,
            DragAxis::Vertical => way.x = 0.0,
            DragAxis::Both => {}
        }
        self.began_position += way;
        self.set_ring_position(self.began_position, place);
    }

    fn after_the_curve(&self, value: f32, view: &TouchView) -> f32 {
        (view.evaluate)(&self.input_curve, value.abs()) * sign(value)
    }
}

impl Behaviour for TouchStickControl {
    fn create_control(&mut self, place: &mut Place, _: &TouchView) {
        self.ring.create("Ring", place, 1000);
        self.knob.create("Knob", place, 1001);
    }

    fn destroy_control(&mut self, place: &Place, view: &TouchView) {
        self.ring.delete();
        self.knob.delete();
        if let Some(touch) = self.current_touch.clone() {
            self.touch_ended(&touch, place, view);
        }
    }

    fn configure_control(&mut self, place: &mut Place, view: &TouchView) {
        self.reset_position = offset_to_world_position(self.anchor, self.offset, self.offset_unit_type, true, view);
        place.position = self.reset_position;
        self.ring.update(true, view);
        self.knob.update(true, view);
        self.world_active_area = view.convert_rect_to_world(self.active_area, self.area_unit_type);
        self.world_knob_range = view.convert_to_world(self.knob_range, self.knob.size_unit_type());
    }

    fn update(&mut self, place: &mut Place, view: &TouchView) {
        if self.dirty {
            self.configure_control(place, view);
            self.dirty = false;
        } else {
            self.ring.update(false, view);
            self.knob.update(false, view);
        }
        if self.is_not_active() {
            self.go_back(place, view);
        }
    }

    fn submit_control_state(&mut self, _: &About, device: &mut InputDevice, tick: Tick) {
        let dead_zones = [self.lower_dead_zone, self.upper_dead_zone];
        submit_analog_value(device, self.target, self.value.into(), dead_zones, tick);
    }

    fn commit_control_state(&mut self, device: &mut InputDevice, tick: Tick) {
        commit_analog(device, self.target, tick);
    }

    fn touch_began(&mut self, touch: &TouchReference, place: &Place, view: &TouchView) {
        if self.is_active() {
            return;
        }
        self.began_position = view.screen_to_world_point(touch.borrow().position);
        let is_in_the_area = self.world_active_area.contains(self.began_position.into());
        let is_on_the_ring = self.ring.contains(self.began_position.into(), place);
        if self.snap_to_initial_touch && (is_in_the_area || is_on_the_ring) {
            self.set_ring_position(self.began_position, place);
            self.set_knob_position(self.began_position, place);
        } else if is_on_the_ring {
            self.set_knob_position(self.began_position, place);
            self.began_position = self.ring_position(place);
        } else {
            return;
        }
        self.current_touch = Some(Rc::clone(touch));
        self.touch_moved(touch, place, view);
        self.ring.set_state(true);
        self.knob.set_state(true);
    }

    fn touch_moved(&mut self, touch: &TouchReference, place: &Place, view: &TouchView) {
        if !self.is_current(touch) {
            return;
        }
        let mut moved = view.screen_to_world_point(touch.borrow().position);
        match (self.lock_to_axis, self.allow_dragging_axis) {
            (LockAxis::Horizontal, DragAxis::Horizontal) => moved.y = self.began_position.y,
            (LockAxis::Vertical, DragAxis::Vertical) => moved.x = self.began_position.x,
            _ => {}
        }
        let way = moved - self.began_position;
        let (normalized, magnitude) = (direction(way), length(way));
        if self.allow_dragging {
            self.drag_along(magnitude, normalized, place);
        }
        let began = self.began_position;
        moved = began + normalized * clamp(magnitude, 0.0, self.world_knob_range);
        match self.lock_to_axis {
            LockAxis::Horizontal => moved.y = began.y,
            LockAxis::Vertical => moved.x = began.x,
            LockAxis::None => {}
        }
        if self.snap_angles != SnapAngles::None {
            moved = snap_to((moved - began).into(), self.snap_angles, view) + began;
        }
        self.set_ring_position(began, place);
        self.set_knob_position(moved, place);
        self.value = (moved - began).map(|part| part / self.world_knob_range);
        self.value.x = self.after_the_curve(self.value.x, view);
        self.value.y = self.after_the_curve(self.value.y, view);
    }

    fn touch_ended(&mut self, touch: &TouchReference, place: &Place, _: &TouchView) {
        if !self.is_current(touch) {
            return;
        }
        self.value = Vec3::ZERO;
        let ring_way = length(self.reset_position - self.ring_position(place));
        let knob_way = length(self.ring_position(place) - self.knob_position(place));
        let resets_at_once = is_zero(self.reset_duration);
        self.ring_reset_speed = if resets_at_once { ring_way } else { ring_way / self.reset_duration };
        self.knob_reset_speed = if resets_at_once { self.knob_range } else { knob_way / self.reset_duration };
        self.current_touch = None;
        self.ring.set_state(false);
        self.knob.set_state(false);
    }

    fn draw_gizmos(&self, place: &Place, gizmos: &mut Gizmos) {
        let ring = self.ring_position(place);
        self.ring.draw_gizmos(ring, YELLOW, gizmos);
        self.knob.draw_gizmos(self.knob_position(place), YELLOW, gizmos);
        gizmos.color = RED;
        gizmos.draw_circle_gizmo(ring.into(), self.world_knob_range);
        gizmos.color = GREEN;
        gizmos.draw_rect_gizmo(self.world_active_area);
    }

    fn end_the_frame(&mut self) {
        self.ring.end_the_frame();
        self.knob.end_the_frame();
    }
}

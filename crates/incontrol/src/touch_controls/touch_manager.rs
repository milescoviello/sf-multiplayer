use std::rc::Rc;

use crate::touch_controls::Gizmos;
use crate::touch_controls::touch_control::About;
use crate::utility::game_object_is_culled_on_current_camera;
use crate::{
    DeviceId, InputControlType, InputDevice, Pointers, Tick, Touch, TouchControl, TouchPhase, TouchPool,
    TouchReference, TouchView, Vector2,
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GizmoShowOption {
    Never,
    WhenSelected,
    UnlessPlaying,
    #[default]
    Always,
}

#[derive(Debug, Default)]
struct Touches {
    mouse: TouchReference,
    cached: TouchPool,
    active: Vec<TouchReference>,
}

#[derive(Debug)]
pub struct TouchManager {
    pub controls_show_gizmos: GizmoShowOption,
    pub enable_controls_on_touch: bool,
    controls_enabled: bool,
    pub controls_layer: i32,
    pub view: TouchView,
    pub pointers: Pointers,
    pub screen: Vector2,
    pub(crate) device: Option<DeviceId>,
    children: Vec<TouchControl>,
    known_children: Option<usize>,
    on_setup: Vec<usize>,
    touches: Option<Touches>,
    is_ready: bool,
    measures_at_the_end_of_the_frame: bool,
}

impl Default for TouchManager {
    fn default() -> Self {
        Self {
            controls_show_gizmos: GizmoShowOption::Always,
            enable_controls_on_touch: false,
            controls_enabled: true,
            controls_layer: 5,
            view: TouchView::default(),
            pointers: Pointers::default(),
            screen: Vector2::ZERO,
            device: None,
            children: vec![],
            known_children: None,
            on_setup: vec![],
            touches: None,
            is_ready: false,
            measures_at_the_end_of_the_frame: false,
        }
    }
}

impl TouchManager {
    pub fn children(&self) -> &[TouchControl] {
        &self.children
    }

    pub fn child_mut(&mut self, index: usize) -> &mut TouchControl {
        &mut self.children[index]
    }

    pub fn add_child(&mut self, control: TouchControl) -> usize {
        let index = self.children.len();
        if control.is_active_and_enabled() {
            self.on_setup.push(index);
        }
        self.children.push(control);
        index
    }

    fn switch_child(&mut self, index: usize, switch: impl FnOnce(&mut TouchControl)) {
        let control = &mut self.children[index];
        let was_on = control.is_active_and_enabled();
        switch(control);
        match (was_on, control.is_active_and_enabled()) {
            (false, true) => self.on_setup.push(index),
            (true, false) => control.on_disable(&self.view),
            _ => {}
        }
    }

    pub fn set_child_enabled(&mut self, index: usize, enabled: bool) {
        self.switch_child(index, |control| control.enabled = enabled);
    }

    pub fn set_child_active(&mut self, index: usize, is_active: bool) {
        self.switch_child(index, |control| control.is_active_in_hierarchy = is_active);
    }

    pub fn controls_enabled(&self) -> bool {
        self.controls_enabled
    }

    pub fn set_controls_enabled(&mut self, value: bool) {
        if self.controls_enabled == value {
            return;
        }
        let Some(known) = self.known_children else { return };
        for index in 0..known {
            self.set_child_enabled(index, value);
        }
        self.controls_enabled = value;
    }

    pub fn touches(&self) -> &[TouchReference] {
        self.touches.as_ref().map_or(&[], |touches| &touches.active)
    }

    pub fn touch_count(&self) -> usize {
        self.touches().len()
    }

    pub fn get_touch(&self, touch_index: usize) -> &TouchReference {
        &self.touches()[touch_index]
    }

    pub fn get_touch_by_finger_id(&self, finger_id: i32) -> Option<TouchReference> {
        self.touches.as_ref()?.cached.find_touch(finger_id)
    }

    pub fn device(&self) -> Option<DeviceId> {
        self.device
    }

    pub(crate) fn on_enable(&mut self) {
        self.known_children = Some(self.children.len());
    }

    pub(crate) fn setup(&mut self, device: DeviceId) {
        self.update_screen_size();
        self.device = Some(device);
        self.create_touches();
        self.call_on_setup();
    }

    fn call_on_setup(&mut self) {
        for index in std::mem::take(&mut self.on_setup) {
            self.children[index].setup(&self.view);
        }
    }

    pub(crate) fn reset(&mut self) {
        self.device = None;
        self.touches = None;
        self.known_children = None;
        self.on_setup.clear();
    }

    pub fn update(&mut self) {
        if !self.is_ready {
            self.measures_at_the_end_of_the_frame = true;
            self.update_screen_size();
            self.is_ready = true;
            return;
        }
        if !self.view.screen_size().is_the_same_as(self.screen) {
            self.update_screen_size();
        }
        self.call_on_setup();
    }

    pub fn update_children(&mut self) {
        for control in self.children.iter_mut().filter(|control| control.is_active_and_enabled()) {
            let (own, place) = control.parts();
            own.update(place, &self.view);
        }
    }

    pub fn end_the_frame(&mut self) {
        if std::mem::take(&mut self.measures_at_the_end_of_the_frame) {
            self.update_screen_size();
        }
        for control in &mut self.children {
            control.parts().0.end_the_frame();
        }
    }

    fn update_screen_size(&mut self) {
        self.view.update_screen_size(self.screen);
        for control in self.children.iter_mut().take(self.known_children.unwrap_or(0)) {
            let (own, place) = control.parts();
            own.configure_control(place, &self.view);
        }
    }

    pub(crate) fn create_device(id: DeviceId) -> InputDevice {
        use InputControlType::{
            Action1, Button0, DPadDown, DPadLeft, DPadRight, DPadUp, LeftBumper, LeftStickDown, LeftStickLeft,
            LeftStickRight, LeftStickUp, LeftTrigger, Menu, RightBumper, RightStickDown, RightStickLeft,
            RightStickRight, RightStickUp, RightTrigger,
        };
        let mut device = InputDevice::with_raw_sticks(id, "Touch Input Device");
        let sticks = [
            LeftStickLeft,
            LeftStickRight,
            LeftStickUp,
            LeftStickDown,
            RightStickLeft,
            RightStickRight,
            RightStickUp,
            RightStickDown,
        ];
        let buttons = [DPadUp, DPadDown, DPadLeft, DPadRight, LeftTrigger, RightTrigger, LeftBumper, RightBumper];
        let actions = InputControlType::numbered(Action1, 4);
        let numbered = InputControlType::numbered(Button0, 20);
        for control_type in sticks.into_iter().chain(buttons).chain(actions).chain([Menu]).chain(numbered) {
            device.add_control(control_type, format!("{control_type:?}"));
        }
        device
    }

    pub(crate) fn update_device(&mut self, device: &mut InputDevice, tick: Tick, delta_time: f32) {
        self.view.realtime_since_startup = tick.realtime_since_startup;
        self.update_touches(device, tick, delta_time);
        self.submit_control_states(device, tick);
    }

    pub(crate) fn commit_device(&mut self, device: &mut InputDevice, tick: Tick) {
        for control in self.known_children().filter(|control| control.is_active_and_enabled()) {
            control.parts().0.commit_control_state(device, tick);
        }
    }

    fn known_children(&mut self) -> impl Iterator<Item = &mut TouchControl> {
        self.children.iter_mut().take(self.known_children.unwrap_or(0))
    }

    fn submit_control_states(&mut self, device: &mut InputDevice, tick: Tick) {
        let Self { children, known_children, view, touches, .. } = self;
        let touches = touches.as_ref().map_or(&[][..], |touches| &touches.active);
        for control in children.iter_mut().take(known_children.unwrap_or(0)) {
            if control.is_active_and_enabled() {
                let (own, place) = control.parts();
                own.submit_control_state(&About { place, view, touches }, device, tick);
            }
        }
    }

    fn create_touches(&mut self) {
        let touches = Touches::default();
        touches.mouse.borrow_mut().finger_id = Touch::FINGER_ID_MOUSE;
        self.touches = Some(touches);
    }

    fn update_touches(&mut self, device: &mut InputDevice, tick: Tick, delta_time: f32) {
        let Some(Touches { mouse, cached, active }) = &mut self.touches else { return };
        active.clear();
        cached.free_ended_touches();
        if mouse.borrow_mut().set_with_mouse_data(&self.pointers, tick.number, delta_time) {
            active.push(Rc::clone(mouse));
        }
        for own in &self.pointers.touches {
            let touch = cached.find_or_create_touch(own.finger_id);
            touch.borrow_mut().set_with_touch_data(own, self.screen.x, tick.number, delta_time);
            active.push(touch);
        }
        for touch in cached.touches() {
            let mut own = touch.borrow_mut();
            if own.phase != TouchPhase::Ended && own.update_tick != tick.number {
                own.phase = TouchPhase::Ended;
                active.push(Rc::clone(touch));
            }
        }
        self.invoke_touch_events(device, tick);
    }

    fn invoke_touch_events(&mut self, device: &mut InputDevice, tick: Tick) {
        let touches = self.touches().to_vec();
        if self.enable_controls_on_touch && !touches.is_empty() && !self.controls_enabled {
            device.request_activation(tick.number);
            self.set_controls_enabled(true);
        }
        for touch in &touches {
            let phase = touch.borrow().phase;
            for index in 0..self.known_children.unwrap_or(0) {
                let control = &mut self.children[index];
                if control.is_active_and_enabled() {
                    let (own, place) = control.parts();
                    match phase {
                        TouchPhase::Began => own.touch_began(touch, place, &self.view),
                        TouchPhase::Moved => own.touch_moved(touch, place, &self.view),
                        TouchPhase::Ended | TouchPhase::Canceled => own.touch_ended(touch, place, &self.view),
                        TouchPhase::Stationary => {}
                    }
                }
            }
        }
    }

    pub fn on_draw_gizmos(&mut self, culling_mask: i32, is_playing: bool, gizmos: &mut Gizmos) {
        let shows = match self.controls_show_gizmos {
            GizmoShowOption::Always => true,
            GizmoShowOption::UnlessPlaying => !is_playing,
            GizmoShowOption::Never | GizmoShowOption::WhenSelected => false,
        };
        if shows {
            for index in 0..self.children.len() {
                self.draw_gizmos_of(index, culling_mask, is_playing, gizmos);
            }
        }
    }

    pub fn on_draw_gizmos_selected(&mut self, index: usize, culling_mask: i32, is_playing: bool, gizmos: &mut Gizmos) {
        if self.controls_show_gizmos == GizmoShowOption::WhenSelected {
            self.draw_gizmos_of(index, culling_mask, is_playing, gizmos);
        }
    }

    fn draw_gizmos_of(&mut self, index: usize, culling_mask: i32, is_playing: bool, gizmos: &mut Gizmos) {
        let control = &mut self.children[index];
        if !control.enabled || game_object_is_culled_on_current_camera(culling_mask, control.place.layer) {
            return;
        }
        let (own, place) = control.parts();
        if !is_playing {
            own.configure_control(place, &self.view);
        }
        own.draw_gizmos(place, gizmos);
    }
}

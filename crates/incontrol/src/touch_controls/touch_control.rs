use sf_physics::math::{Vec3, vec3};
use sf_physics::script::{angle_degrees, cross, length, turn_vector};

use crate::touch_controls::Gizmos;
use crate::utility::{apply_circular_dead_zone, mathf_round};
use crate::{
    InputControlType, InputDevice, Tick, TouchButtonControl, TouchControlAnchor, TouchReference, TouchStickControl,
    TouchSwipeControl, TouchTrackControl, TouchUnitType, TouchView, Vector2, anchor_to_view_point, round_vector,
};

macro_rules! button_targets {
    ($($target:ident)*) => {
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
        pub enum ButtonTarget {
            #[default]
            None,
            $($target,)*
        }

        impl ButtonTarget {
            pub fn control_type(self) -> Option<InputControlType> {
                match self {
                    Self::None => None,
                    $(Self::$target => Some(InputControlType::$target),)*
                }
            }
        }
    };
}

button_targets! {
    DPadDown DPadLeft DPadRight DPadUp LeftTrigger RightTrigger LeftBumper RightBumper
    Action1 Action2 Action3 Action4 Action5 Action6 Action7 Action8 Action9 Action10 Action11 Action12 Menu
    Button0 Button1 Button2 Button3 Button4 Button5 Button6 Button7 Button8 Button9
    Button10 Button11 Button12 Button13 Button14 Button15 Button16 Button17 Button18 Button19
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AnalogTarget {
    #[default]
    None,
    LeftStick,
    RightStick,
    Both,
}

impl AnalogTarget {
    fn is_left(self) -> bool {
        matches!(self, Self::LeftStick | Self::Both)
    }

    fn is_right(self) -> bool {
        matches!(self, Self::RightStick | Self::Both)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SnapAngles {
    #[default]
    None,
    Four,
    Eight,
    Sixteen,
}

#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub position: Vec3,
    pub layer: i32,
}

#[derive(Debug)]
pub enum TouchControlKind {
    Stick(Box<TouchStickControl>),
    Button(TouchButtonControl),
    Track(TouchTrackControl),
    Swipe(TouchSwipeControl),
}

#[derive(Debug)]
pub struct TouchControl {
    pub(super) enabled: bool,
    pub(super) is_active_in_hierarchy: bool,
    pub place: Place,
    pub kind: TouchControlKind,
}

pub(super) trait Behaviour {
    fn create_control(&mut self, place: &mut Place, view: &TouchView);
    fn destroy_control(&mut self, place: &Place, view: &TouchView);
    fn configure_control(&mut self, place: &mut Place, view: &TouchView);
    fn update(&mut self, place: &mut Place, view: &TouchView);
    fn submit_control_state(&mut self, about: &About, device: &mut InputDevice, tick: Tick);
    fn commit_control_state(&mut self, device: &mut InputDevice, tick: Tick);
    fn touch_began(&mut self, touch: &TouchReference, place: &Place, view: &TouchView);
    fn touch_moved(&mut self, touch: &TouchReference, place: &Place, view: &TouchView);
    fn touch_ended(&mut self, touch: &TouchReference, place: &Place, view: &TouchView);
    fn draw_gizmos(&self, place: &Place, gizmos: &mut Gizmos);
    fn end_the_frame(&mut self) {}
}

pub(super) struct About<'a> {
    pub place: &'a Place,
    pub view: &'a TouchView,
    pub touches: &'a [TouchReference],
}

impl TouchControl {
    pub fn new(kind: TouchControlKind, place: Place) -> Self {
        Self { enabled: true, is_active_in_hierarchy: true, place, kind }
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    pub fn is_active_in_hierarchy(&self) -> bool {
        self.is_active_in_hierarchy
    }

    pub(super) fn is_active_and_enabled(&self) -> bool {
        self.enabled && self.is_active_in_hierarchy
    }

    pub(super) fn parts(&mut self) -> (&mut dyn Behaviour, &mut Place) {
        let own: &mut dyn Behaviour = match &mut self.kind {
            TouchControlKind::Stick(own) => own.as_mut(),
            TouchControlKind::Button(own) => own,
            TouchControlKind::Track(own) => own,
            TouchControlKind::Swipe(own) => own,
        };
        (own, &mut self.place)
    }

    pub(super) fn on_disable(&mut self, view: &TouchView) {
        let (own, place) = self.parts();
        own.destroy_control(place, view);
    }

    pub(super) fn setup(&mut self, view: &TouchView) {
        if self.enabled {
            let (own, place) = self.parts();
            own.create_control(place, view);
            own.configure_control(place, view);
        }
    }
}

pub(super) fn offset_to_world_position(
    anchor: TouchControlAnchor,
    offset: Vector2,
    offset_unit_type: TouchUnitType,
    lock_aspect_ratio: bool,
    view: &TouchView,
) -> Vec3 {
    let away = match offset_unit_type {
        TouchUnitType::Pixels => Vec3::from(round_vector(offset).times(view.pixel_to_world())),
        TouchUnitType::Percent if lock_aspect_ratio => Vec3::from(offset) * view.percent_to_world(),
        TouchUnitType::Percent => Vec3::from(offset).multiply(view.view_size()),
    };
    view.view_to_world_point(anchor_to_view_point(anchor)) + away
}

pub(super) fn submit_button_state(device: &mut InputDevice, target: ButtonTarget, state: bool, tick: Tick) {
    if let Some(control_type) = target.control_type() {
        device.update_with_state(control_type, state, tick);
    }
}

pub(super) fn submit_button_value(device: &mut InputDevice, target: ButtonTarget, value: f32, tick: Tick) {
    if let Some(control_type) = target.control_type() {
        device.update_with_value(control_type, value, tick);
    }
}

pub(super) fn commit_button(device: &mut InputDevice, target: ButtonTarget, tick: Tick) {
    if let Some(control) = target.control_type().and_then(|control_type| device.control_mut(control_type)) {
        control.commit(tick);
    }
}

pub(super) fn submit_analog_value(
    device: &mut InputDevice,
    target: AnalogTarget,
    value: Vector2,
    [lower_dead_zone, upper_dead_zone]: [f32; 2],
    tick: Tick,
) {
    let value = apply_circular_dead_zone(value.x, value.y, lower_dead_zone, upper_dead_zone);
    if target.is_left() {
        device.update_left_stick_with_value(value, tick);
    }
    if target.is_right() {
        device.update_right_stick_with_value(value, tick);
    }
}

pub(super) fn commit_analog(device: &mut InputDevice, target: AnalogTarget, tick: Tick) {
    if target.is_left() {
        device.commit_left_stick(tick);
    }
    if target.is_right() {
        device.commit_right_stick(tick);
    }
}

pub(super) fn submit_raw_analog_value(device: &mut InputDevice, target: AnalogTarget, raw_value: Vector2, tick: Tick) {
    if target.is_left() {
        device.update_left_stick_with_raw_value(raw_value, tick);
    }
    if target.is_right() {
        device.update_right_stick_with_raw_value(raw_value, tick);
    }
}

pub(super) fn snap_to(vector: Vector2, snap_angles: SnapAngles, view: &TouchView) -> Vec3 {
    let angles = match snap_angles {
        SnapAngles::None => return vector.into(),
        SnapAngles::Four => 4.0,
        SnapAngles::Eight => 8.0,
        SnapAngles::Sixteen => 16.0,
    };
    snap_to_angle(vector, 360.0 / angles, view)
}

fn snap_to_angle(vector: Vector2, snap_angle: f32, view: &TouchView) -> Vec3 {
    const UP: Vec3 = vec3(0.0, 1.0, 0.0);
    let vector = Vec3::from(vector);
    let angle = angle_degrees(vector, UP);
    let long = length(vector);
    if angle < snap_angle / 2.0 {
        return vec3(0.0 * long, long, 0.0);
    }
    if angle > 180.0 - snap_angle / 2.0 {
        return vec3(-0.0 * long, -long, 0.0);
    }
    let steps = mathf_round(angle / snap_angle);
    let rest = (f64::from(steps) * f64::from(snap_angle) - f64::from(angle)) as f32;
    turn_vector((view.angle_axis)(cross(UP, vector), rest), vector)
}

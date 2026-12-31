use super::{BLUE, GREEN, Look, RED, Spin, WHITE, YELLOW, buttons, value_of};
use crate::utility::lerp;
use crate::{DeviceId, DrivenDevice, Input, InputControlType, InputDevice, InputManager, KeyCode, Tick, Vector2};

const SENSITIVITY: f32 = 0.1;
const MOUSE_SCALE: f32 = 0.05;
const CONTROLS: [(InputControlType, &str); 12] = [
    (InputControlType::LeftStickLeft, "Left Stick Left"),
    (InputControlType::LeftStickRight, "Left Stick Right"),
    (InputControlType::LeftStickUp, "Left Stick Up"),
    (InputControlType::LeftStickDown, "Left Stick Down"),
    (InputControlType::RightStickLeft, "Right Stick Left"),
    (InputControlType::RightStickRight, "Right Stick Right"),
    (InputControlType::RightStickUp, "Right Stick Up"),
    (InputControlType::RightStickDown, "Right Stick Down"),
    (InputControlType::Action1, "A"),
    (InputControlType::Action2, "B"),
    (InputControlType::Action3, "X"),
    (InputControlType::Action4, "Y"),
];

#[derive(Clone, Copy, Debug, Default)]
pub struct VirtualDevice {
    keyboard: Vector2,
    mouse: Vector2,
}

impl DrivenDevice for VirtualDevice {
    fn name(&self) -> &'static str {
        "Virtual Controller"
    }

    fn add_the_controls(&self, device: &mut InputDevice) {
        for (control, handle) in CONTROLS {
            device.add_control(control, handle);
        }
    }

    fn update(&mut self, device: &mut InputDevice, input: &dyn Input, tick: Tick, delta_time: f32) {
        let left = self.get_vector_from_keyboard(input, delta_time, true);
        device.update_left_stick_with_value(left, tick);
        let right = self.get_vector_from_mouse(input, delta_time, true);
        device.update_right_stick_with_raw_value(right, tick);
        let keys = [KeyCode::Space, KeyCode::S, KeyCode::D, KeyCode::F];
        for (action, key) in super::ACTIONS.into_iter().zip(keys) {
            device.update_with_state(action, input.key(key), tick);
        }
        device.commit(tick);
    }
}

impl VirtualDevice {
    pub(super) fn get_vector_from_keyboard(&mut self, input: &dyn Input, delta_time: f32, smoothed: bool) -> Vector2 {
        let next = Vector2 { x: get_x_from_keyboard(input), y: get_y_from_keyboard(input) };
        self.keyboard = follow(self.keyboard, next, delta_time, smoothed);
        self.keyboard
    }

    pub(super) fn get_vector_from_mouse(&mut self, input: &dyn Input, delta_time: f32, smoothed: bool) -> Vector2 {
        let [x, y] = ["mouse x", "mouse y"].map(|axis| input.axis_raw(axis) * MOUSE_SCALE);
        self.mouse = follow(self.mouse, Vector2 { x, y }, delta_time, smoothed);
        self.mouse
    }
}

fn follow(last: Vector2, next: Vector2, delta_time: f32, smoothed: bool) -> Vector2 {
    if !smoothed {
        return next;
    }
    let [x, y] =
        [(last.x, next.x), (last.y, next.y)].map(|(last, next)| apply_smoothing(last, next, delta_time, SENSITIVITY));
    Vector2 { x, y }
}

fn get_x_from_keyboard(input: &dyn Input) -> f32 {
    let left = if input.key(KeyCode::LeftArrow) { -1.0 } else { 0.0 };
    let right = if input.key(KeyCode::RightArrow) { 1.0 } else { 0.0 };
    left + right
}

fn get_y_from_keyboard(input: &dyn Input) -> f32 {
    let up = if input.key(KeyCode::UpArrow) { 1.0 } else { 0.0 };
    let down = if input.key(KeyCode::DownArrow) { -1.0 } else { 0.0 };
    up + down
}

fn is_about_one(own: f32) -> bool {
    const CLOSE: f64 = 1e-6;
    (1.0 - f64::from(own)).abs() < CLOSE
}

pub(super) fn apply_smoothing(last_value: f32, this_value: f32, delta_time: f32, sensitivity: f32) -> f32 {
    let sensitivity = sensitivity.clamp(0.001, 1.0);
    if is_about_one(sensitivity) {
        return this_value;
    }
    lerp(last_value, this_value, sf_physics::script::product([delta_time, sensitivity, 100.0]) as f32)
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct VirtualLook {
    pub left: Look,
    pub right: Spin,
}

#[derive(Clone, Copy, Debug)]
pub struct VirtualDeviceExample {
    pub virtual_device: DeviceId,
}

impl VirtualDeviceExample {
    pub fn on_enable(manager: &mut InputManager) -> Self {
        Self { virtual_device: manager.attach_at_the_setup(Box::new(VirtualDevice::default())) }
    }

    pub fn on_disable(&self, manager: &mut InputManager) {
        manager.detach_driven_device(self.virtual_device);
    }

    pub fn update(&self, manager: &InputManager, delta_time: f32) -> VirtualLook {
        let device = manager.active_device();
        let spin = |x, y| Spin::new(delta_time, value_of(device, x), value_of(device, y));
        let pressed = buttons(device, |button| button.is_pressed()).into_iter().zip([GREEN, RED, BLUE, YELLOW]);
        let color = pressed.rev().find(|(is_pressed, _)| *is_pressed).map_or(WHITE, |(_, color)| color);
        let left = spin(InputControlType::LeftStickX, InputControlType::LeftStickY);
        let right = spin(InputControlType::RightStickX, InputControlType::RightStickY);
        VirtualLook { left: Look { spin: Some(left), color }, right }
    }
}

use sf_runtime::{single_to_string, single_with_decimals};

use crate::utility::{absolute_is_over_threshold, target_is_alias};
use crate::{
    Color, DeviceChange, Gizmos, Input, InputControlType, InputDevice, InputError, InputManager, KeyCode, LogMessage,
    LogMessageType, NativeInputDevice, NativeInputDeviceManager, Rect, TwoAxisInputControl, Vector2,
};

const WHITE: Color = [1.0, 1.0, 1.0, 1.0];
const YELLOW: Color = [1.0, 47.0 / 51.0, 0.015_686_275, 1.0];
const ORANGE: Color = [1.0, 0.7, 0.2, 1.0];
const RED: Color = [1.0, 0.0, 0.0, 1.0];
const GREEN: Color = [0.0, 1.0, 0.0, 1.0];
const BLUE: Color = [0.0, 0.0, 1.0, 1.0];
const CYAN: Color = [0.0, 1.0, 1.0, 1.0];
const LINE_HEIGHT: i32 = 15;

#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    pub place: Rect,
    pub text: String,
    pub color: Color,
}

#[derive(Clone, Debug)]
struct Page {
    labels: Vec<Label>,
    color: Color,
    left: i32,
    top: i32,
    width: i32,
}

impl Page {
    fn new(left: i32, top: i32, width: i32) -> Self {
        Self { labels: vec![], color: WHITE, left, top, width }
    }

    fn write(&mut self, text: impl Into<String>) {
        let [x, y, width, height] = [self.left, self.top, self.width, self.top + 10].map(|own| own as f32);
        self.labels.push(Label { place: Rect { x, y, width, height }, text: text.into(), color: self.color });
    }

    fn write_line(&mut self, text: impl Into<String>) {
        self.write(text);
        self.top += LINE_HEIGHT;
    }

    fn write_value(&mut self, name: &str, value: Option<f32>, color: Color) {
        self.color = if value.is_some() { GREEN } else { color };
        let value = value.map_or_else(String::new, |value| format!("= {}", single_to_string(value)));
        self.write_line(format!("{name} {value}"));
    }
}

#[derive(Clone, Debug, Default)]
pub struct TestInputManager {
    log_messages: Vec<LogMessage>,
    is_paused: bool,
}

pub(crate) fn vector_to_string(own: Vector2) -> String {
    format!("({}, {})", single_with_decimals(own.x, 1), single_with_decimals(own.y, 1))
}

fn write_the_sticks(page: &mut Page, device: &InputDevice, color: Color) {
    use InputControlType::{Command, DPadX, DPadY, LeftStickX, LeftStickY, RightStickX, RightStickY};
    let of = |control_type| {
        device.get_control(control_type).filter(|control| control.is_pressed()).map(|control| control.value())
    };
    let angle = |stick: &TwoAxisInputControl| stick.is_pressed().then(|| stick.angle());
    page.write_value("Command", of(Command), color);
    page.write_value("Left Stick X", of(LeftStickX), color);
    page.write_value("Left Stick Y", of(LeftStickY), color);
    page.write_value("Left Stick A", angle(&device.left_stick), color);
    page.write_value("Right Stick X", of(RightStickX), color);
    page.write_value("Right Stick Y", of(RightStickY), color);
    page.write_value("Right Stick A", angle(&device.right_stick), color);
    page.write_value("DPad X", of(DPadX), color);
    page.write_value("DPad Y", of(DPadY), color);
}

fn write_a_device(page: &mut Page, device: &InputDevice, is_active: bool, natives: Option<&NativeInputDeviceManager>) {
    let color = if is_active { YELLOW } else { WHITE };
    page.top = 35;
    page.color = if device.is_known { color } else { RED };
    page.write_line(if device.is_known { device.name.as_str() } else { "Unknown Device" });
    page.color = color;
    if !device.is_known {
        page.write_line(device.meta.as_str());
    }
    page.write_line(format!("Style: {}", device.device_style.name()));
    page.write_line(format!("GUID: {}", device.guid));
    page.write_line(format!("SortOrder: {}", device.sort_order));
    page.write_line(format!("LastChangeTick: {}", device.last_change_tick()));
    if let Some(info) = natives.and_then(|natives| natives.device(device.id)).map(NativeInputDevice::info) {
        let (vendor, product, version) = (info.vendor_id, info.product_id, info.version_number);
        page.write_line(format!("VID = 0x{vendor:x}, PID = 0x{product:x}, VER = 0x{version:x}"));
    }
    page.top += LINE_HEIGHT;
    for control in device.controls().iter().filter(|control| !target_is_alias(control.target)) {
        let name = if device.is_known {
            format!("{} ({})", control.target.name(), control.handle)
        } else {
            control.handle.clone().into_owned()
        };
        page.write_value(&name, control.is_pressed().then(|| control.value()), color);
    }
    page.top += LINE_HEIGHT;
    if device.is_known {
        write_the_sticks(page, device, if is_active { ORANGE } else { WHITE });
    }
    page.color = CYAN;
    if let Some(any_button) = device.any_button() {
        page.write(format!("AnyButton = {}", any_button.handle));
    }
}

impl TestInputManager {
    pub fn on_enable(&mut self, manager: &mut InputManager) -> f32 {
        self.is_paused = false;
        manager.logs.logger.is_listened_to = true;
        1.0
    }

    pub fn add_log_message(&mut self, message: &LogMessage) {
        self.log_messages.push(message.clone());
    }

    pub fn log_device_changes(&self, manager: &mut InputManager, changes: &[DeviceChange]) {
        for change in changes {
            let (what, id) = match change {
                DeviceChange::Attached(id) => ("Attached: ", Some(*id)),
                DeviceChange::Detached(id) => ("Detached: ", Some(*id)),
                DeviceChange::ActiveDeviceChanged(id) => ("Active device changed to: ", *id),
            };
            let name = id.and_then(|id| manager.device(id)).map_or("None", |device| &device.name);
            let text = format!("{what}{name}");
            manager.logs.log_to_the_engine(LogMessageType::Info, text);
        }
    }

    pub fn handle_input_update(&mut self, manager: &InputManager, input: &impl Input) -> Option<f32> {
        let time_scale = self.check_for_pause_button(manager, input);
        for device in manager.devices() {
            let [left, right] = [InputControlType::LeftTrigger, InputControlType::RightTrigger];
            manager.vibrate(device.id, device.value_of(left), device.value_of(right), input);
        }
        time_scale
    }

    pub fn update(
        &self,
        manager: &mut InputManager,
        input: &impl Input,
        load_scene: &mut dyn FnMut(&str),
    ) -> Result<(), InputError> {
        if input.key_went_down(KeyCode::R) {
            load_scene("TestInputManager");
        }
        if input.key_went_down(KeyCode::E) {
            manager.set_enabled(!manager.enabled())?;
        }
        Ok(())
    }

    fn check_for_pause_button(&mut self, manager: &InputManager, input: &impl Input) -> Option<f32> {
        if !input.key_went_down(KeyCode::P) && !manager.command_was_pressed() {
            return None;
        }
        self.is_paused = !self.is_paused;
        Some(if self.is_paused { 0.0 } else { 1.0 })
    }

    pub fn on_gui(&self, manager: &InputManager, [screen_width, screen_height]: [i32; 2]) -> Vec<Label> {
        let count = manager.devices().count() as i32;
        let column = screen_width / count.max(1);
        let mut page = Page::new(10, 10, 10 + column);
        let active = manager.active_device();
        let direction = active.map_or(Vector2::ZERO, |device| device.direction().value());
        if self.is_paused {
            page.color = RED;
            page.write("+++ PAUSED +++");
        } else {
            let platform = manager.platform();
            page.write(format!("Devices: (Platform: {platform}) {}", vector_to_string(direction)));
        }
        for device in manager.devices() {
            let is_active = active.is_some_and(|active| active.id == device.id);
            write_a_device(&mut page, device, is_active, manager.native_input_device_manager());
            page.left += column;
            page.width = page.left + column;
        }
        (page.left, page.top, page.width) = (10, screen_height - (10 + LINE_HEIGHT), screen_width);
        for message in self.log_messages.iter().rev() {
            page.color = match message.message_type {
                LogMessageType::Info => continue,
                LogMessageType::Warning => YELLOW,
                LogMessageType::Error => WHITE,
            };
            for line in message.text.split('\n') {
                page.write(line);
                page.top -= LINE_HEIGHT;
            }
        }
        page.labels
    }

    pub fn draw_unity_input_debugger(&self, input: &impl Input, screen_width: i32) -> Vec<Label> {
        const INPUTS: usize = 20;
        let left = screen_width / 2;
        let mut page = Page::new(left, 10, left + 300);
        for (joystick_id, name) in (1..).zip(input.joystick_names()) {
            page.write(format!("Joystick {joystick_id}: \"{name}\""));
            page.top += 20;
            let pressed = (0..INPUTS).filter(|button| input.joystick_button(joystick_id, *button));
            let pressed: Vec<String> = pressed.map(|button| format!("B{button}  ")).collect();
            page.write(format!("Buttons: {}", pressed.concat()));
            page.top += 20;
            let analogs = (0..INPUTS).map(|analog| (analog, input.joystick_analog(joystick_id, analog)));
            let moved = analogs.filter(|(_, value)| absolute_is_over_threshold(*value, 0.2));
            let moved = moved.map(|(analog, value)| format!("A{analog}: {}  ", single_with_decimals(value, 2)));
            page.write(format!("Analogs: {}", moved.collect::<Vec<_>>().concat()));
            page.top += 20 + 25;
        }
        page.labels
    }

    pub fn on_draw_gizmos(&self, manager: &InputManager) -> Gizmos {
        let mut gizmos = Gizmos::default();
        let active = manager.active_device();
        let sticks = [active.map(InputDevice::direction), active.map(|device| &device.right_stick)];
        for ((stick, x), color) in sticks.into_iter().zip([-3.0, 3.0]).zip([BLUE, RED]) {
            let from = Vector2 { x, y: -1.0 };
            let to = from.plus(stick.map_or(Vector2::ZERO, TwoAxisInputControl::value).times(2.0));
            gizmos.color = color;
            gizmos.draw_sphere(from.into(), 0.1);
            gizmos.draw_line(from.into(), to.into());
            gizmos.draw_sphere(to.into(), 1.0);
        }
        gizmos
    }
}

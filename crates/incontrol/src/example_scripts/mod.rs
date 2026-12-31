use sf_physics::script::product;

use crate::{Color, InputControl, InputControlType, InputDevice, Rect};

mod basic;
mod bindings;
mod interface_movement;
mod keyboard_and_mouse;
mod multiplayer_basic;
mod multiplayer_with_bindings;
#[cfg(test)]
pub(crate) mod tests;
mod touch;
mod virtual_device;

pub use basic::BasicExample;
pub use bindings::BindingsExample;
pub use interface_movement::{Button, ButtonManager, follow_the_focus};
pub use keyboard_and_mouse::what_the_cube_says;
pub use multiplayer_basic::{Player, PlayerManager};
pub use multiplayer_with_bindings::{PlayerManagerWithBindings, PlayerWithBindings};
pub use touch::CubeController;
pub use virtual_device::{VirtualDevice, VirtualDeviceExample, VirtualLook};

const WHITE: Color = [1.0, 1.0, 1.0, 1.0];
const RED: Color = [1.0, 0.0, 0.0, 1.0];
const GREEN: Color = [0.0, 1.0, 0.0, 1.0];
const BLUE: Color = [0.0, 0.0, 1.0, 1.0];
const YELLOW: Color = [1.0, 47.0 / 51.0, 0.015_686_275, 1.0];
const GLASS: Color = [1.0, 1.0, 1.0, 0.2];
const LINE: f32 = 22.0;

pub trait Gui {
    fn label(&mut self, place: Rect, text: &str);
    fn button(&mut self, place: Rect, text: &str) -> bool;
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Spin {
    pub radians_about_down: f32,
    pub radians_about_right: f32,
}

impl Spin {
    fn new(delta_time: f32, x: f32, y: f32) -> Self {
        const TO_RADIANS: f32 = 0.017_453_292;
        const DEGREES_PER_SECOND: f32 = 500.0;
        let radians = |lean: f32| product([DEGREES_PER_SECOND, delta_time, lean]) as f32 * TO_RADIANS;
        Self { radians_about_down: radians(x), radians_about_right: radians(y) }
    }

    fn after(delta_time: f32, device: Option<&InputDevice>) -> Self {
        let lean = device.map_or_else(Default::default, |device| device.direction().value());
        Self::new(delta_time, lean.x, lean.y)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub spin: Option<Spin>,
    pub color: Color,
}

fn value_of(device: Option<&InputDevice>, control: InputControlType) -> f32 {
    device.and_then(|device| device.get_control(control)).map_or(0.0, |control| control.value())
}

const ACTIONS: [InputControlType; 4] =
    [InputControlType::Action1, InputControlType::Action2, InputControlType::Action3, InputControlType::Action4];

fn buttons(device: Option<&InputDevice>, is: impl Fn(&InputControl) -> bool) -> [bool; 4] {
    ACTIONS.map(|control| device.and_then(|device| device.get_control(control)).is_some_and(&is))
}

fn first_color(pressed: [bool; 4]) -> Color {
    let color =
        pressed.into_iter().zip([GREEN, RED, BLUE, YELLOW]).find_map(|(is_pressed, color)| is_pressed.then_some(color));
    color.unwrap_or(WHITE)
}

fn half_way(a: Color, b: Color) -> Color {
    std::array::from_fn(|part| crate::utility::lerp(a[part], b[part], 0.5))
}

fn line(left: f32, top: f32, width: f32) -> Rect {
    Rect { x: left, y: top, width, height: top + LINE }
}

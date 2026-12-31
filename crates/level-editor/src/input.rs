use sf_incontrol::KeyCode;
use sf_physics::math::Vec3;

pub trait Input {
    fn key(&self, key: KeyCode) -> bool;
    fn key_down(&self, key: KeyCode) -> bool;
    fn mouse_button(&self, button: i32) -> bool;
    fn mouse_button_down(&self, button: i32) -> bool;
    fn mouse_button_up(&self, button: i32) -> bool;
    fn mouse_position(&self) -> Vec3;
    fn axis(&self, name: &str) -> f32;
}

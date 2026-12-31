use sf_physics::math::Vec3;

use super::label::Label;

pub trait Pointer {
    fn is_over(&self, label: &Label) -> bool;
    fn visible_character(&self, label: &Label) -> Option<usize>;
    fn word(&self, label: &Label) -> Option<usize>;
    fn line(&self, label: &Label) -> Option<usize>;
    fn link(&self, label: &Label) -> Option<usize>;
    fn on_the_plane_of(&self, label: &Label) -> Vec3;
    fn holds_shift(&self) -> bool;
}

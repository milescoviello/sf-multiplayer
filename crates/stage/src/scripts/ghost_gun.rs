use crate::level::Materials;

#[derive(Clone, Copy, Debug)]
pub struct GhostGun {
    is_on: bool,
}

impl Default for GhostGun {
    fn default() -> Self {
        Self { is_on: true }
    }
}

impl GhostGun {
    pub fn update(&mut self, cant_be_pickled_up_for: f32) -> Option<Materials> {
        let was_on = std::mem::replace(&mut self.is_on, cant_be_pickled_up_for <= 0.0);
        was_on.then_some(if self.is_on { Materials::On } else { Materials::Off })
    }
}

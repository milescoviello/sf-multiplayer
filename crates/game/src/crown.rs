use sf_physics::math::Vec3;
use sf_stage::{Coroutines, Yield};

const CROWN_LEVELS: usize = 3;

#[derive(Clone, Copy, Debug)]
pub struct Crown {
    pub crown_barrer: Option<usize>,
    pub position: Option<Vec3>,
    pub crown_levels: [bool; CROWN_LEVELS],
    target: Option<usize>,
    level: usize,
}

impl Default for Crown {
    fn default() -> Self {
        Self { crown_barrer: None, position: None, crown_levels: [true, false, false], target: None, level: 0 }
    }
}

impl Crown {
    pub fn update(&mut self, place_of_the_head: impl FnOnce(usize) -> Option<Vec3>) {
        self.position = self.target.and_then(place_of_the_head).or(self.position);
    }

    pub fn king_to_follow(&self) -> Option<usize> {
        self.target
    }

    pub fn set_new_king(&mut self, character: Option<usize>) {
        if character.is_some() {
            (self.target, self.crown_barrer) = (character, character);
        }
    }

    pub(crate) fn forget(&mut self, player: usize) {
        if self.target == Some(player) {
            (self.target, self.crown_barrer) = (None, None);
        }
    }

    pub fn reset_king(&mut self) {
        self.level = 0;
        self.set_crown_level(self.level);
    }

    pub fn set_crown_level(&mut self, index: usize) {
        if index >= CROWN_LEVELS {
            return self.reset_king();
        }
        self.crown_levels = std::array::from_fn(|own| own == index);
    }

    pub fn change_owner(coroutines: &mut Coroutines<()>) {
        const SECONDS: f32 = 1.0;
        coroutines.wait(Yield::WaitForSeconds(SECONDS), ());
    }
}

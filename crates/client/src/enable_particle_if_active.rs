#[derive(Clone, Debug, Default)]
pub struct EnableParticleIfActive {
    pub parts: Vec<usize>,
}

impl EnableParticleIfActive {
    pub fn update(&self, is_the_weapon_active: bool, mut enable_emission: impl FnMut(usize, bool)) {
        for part in &self.parts {
            enable_emission(*part, is_the_weapon_active);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::EnableParticleIfActive;
    use crate::answers::{compare, list, yes};

    #[test]
    fn flames_come_only_while_a_weapon_is_active_as_in_the_game() {
        compare("EnableParticleIfActive", |dice, told| {
            dice.roll(1_000_000);
            let own = EnableParticleIfActive { parts: (0..dice.roll(4) as usize).collect() };
            let mut emits = vec![true; own.parts.len()];
            for _ in 0..12 {
                let is_put_away = dice.one_in(4);
                let is_active = dice.chance();
                own.update(is_active && !is_put_away, |part, is_on| emits[part] = is_on);
                told.say(list(emits.iter().map(|is_on| yes(*is_on))));
            }
        });
    }
}

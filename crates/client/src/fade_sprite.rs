#[derive(Clone, Copy, Debug)]
pub struct FadeSprite {
    pub alpha: f32,
}

impl FadeSprite {
    pub fn update(&mut self, delta_time: f32) -> bool {
        const FADES_PER_SECOND: f32 = 2.0;
        self.alpha -= delta_time * FADES_PER_SECOND;
        self.alpha >= 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::FadeSprite;
    use crate::answers::{compare, yes};

    #[test]
    fn a_copy_fades_as_in_the_game() {
        compare("FadeSprite", |dice, answers| {
            dice.roll(1_000_000);
            dice.chance();
            let [red, green, blue] = [0; 3].map(|_| dice.roll(5) as f32 / 4.0);
            let mut own = FadeSprite { alpha: dice.roll(8) as f32 / 7.0 };
            for _ in 0..40 {
                let is_there = own.update(dice.of(&[1.0, 3.0, 9.0]) / 210.0);
                let color = [red, green, blue, own.alpha].map(|part| format!("{:08x}", part.to_bits())).join(",");
                answers.say(format!("{color} {}", yes(is_there)));
                if !is_there {
                    break;
                }
            }
        });
    }
}

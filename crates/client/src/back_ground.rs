use sf_physics::math::{Vec3, vec3};
use sf_physics::script::{clamp, lerp};

pub type Color = [f32; 4];

#[derive(Clone, Debug, Default)]
pub struct BackGround {
    pub start_scale: Vec3,
    pub local_scale: Vec3,
    pub position: Vec3,
    pub sprites: Vec<Color>,
    start_colors: Vec<Color>,
    leaving: bool,
}

fn see_through([red, green, blue, _]: Color) -> Color {
    [red, green, blue, 0.0]
}

fn lerp_color(from: Color, to: Color, share: f32) -> Color {
    std::array::from_fn(|part| lerp(from[part], to[part], share))
}

impl BackGround {
    pub fn start(position: Vec3, local_scale: Vec3, sprites: Vec<Color>, last_applied_scale: f32) -> Self {
        Self {
            start_scale: local_scale,
            local_scale: local_scale.map(|part| part * last_applied_scale),
            position,
            sprites: sprites.iter().copied().map(see_through).collect(),
            start_colors: sprites,
            leaving: false,
        }
    }

    pub fn grow_with_the_map(&mut self, scale: f32) {
        self.local_scale = self.start_scale.map(|part| part * scale);
    }

    pub fn come_at_once(&mut self) {
        self.sprites.clone_from(&self.start_colors);
    }

    pub fn late_update(&mut self, still_in_menu: bool, delta_time: f32) {
        const LONGEST: f32 = 0.02;
        const PER_SECOND: f32 = 3.0;
        const BEHIND_EVERYTHING: Vec3 = vec3(15.0, 0.0, 0.0);
        let share = clamp(delta_time, 0.0, LONGEST) * PER_SECOND;
        for (color, start) in self.sprites.iter_mut().zip(&self.start_colors) {
            *color = lerp_color(*color, if self.leaving { see_through(*start) } else { *start }, share);
        }
        if !still_in_menu {
            self.position = BEHIND_EVERYTHING;
        }
    }

    pub fn fade_out(&mut self) {
        self.leaving = true;
    }

    /// The game fades the first background it finds, and some laser maps have three.
    pub fn leave_with_the_map(backgrounds: &mut [Self]) {
        backgrounds.iter_mut().take(1).for_each(Self::fade_out);
    }
}

#[cfg(test)]
mod tests {
    use sf_physics::math::vec3;

    use super::BackGround;
    use crate::answers::compare;
    use crate::dice::Dice;

    fn share(dice: &mut Dice, parts: f32) -> f32 {
        dice.roll(17) as f32 / parts
    }

    fn text(parts: impl IntoIterator<Item = f32>) -> String {
        parts.into_iter().map(|part| format!("{:08x}", part.to_bits())).collect::<Vec<_>>().join(",")
    }

    #[test]
    fn only_the_first_background_of_a_map_goes_with_it() {
        let unit = vec3(1.0, 1.0, 1.0);
        let mut backgrounds = vec![BackGround::start(unit, unit, vec![[0.2, 0.2, 0.2, 1.0]], 1.0); 3];
        backgrounds.iter_mut().for_each(BackGround::come_at_once);
        BackGround::leave_with_the_map(&mut backgrounds);
        for own in &mut backgrounds {
            own.late_update(false, 0.02);
        }
        assert_eq!(backgrounds.iter().map(|own| own.sprites[0][3] < 1.0).collect::<Vec<_>>(), [true, false, false]);
    }

    #[test]
    fn a_background_comes_and_goes_as_in_the_game() {
        compare("BackGround", |dice, answers| {
            dice.roll(1_000_000);
            let sprites = dice.some(1, 3, |_, _| [0.0; 4]);
            let sprites = sprites.iter().map(|_| std::array::from_fn(|_| share(dice, 16.0))).collect();
            let scale = vec3(1.0, share(dice, 9.0), share(dice, 9.0));
            let last_applied_scale = (f64::from(0.3_f32) + f64::from(share(dice, 9.0))) as f32;
            let mut still_in_menu = dice.chance();
            let mut own = BackGround::start(vec3(3.0, 1.0, 2.0), scale, sprites, last_applied_scale);
            let [start_scale, local_scale] = [own.start_scale, own.local_scale].map(|scale| text(scale.to_array()));
            answers.say(format_args!("{start_scale} {local_scale}"));
            for _ in 0..20 {
                let seconds = dice.of(&[1.0 / 60.0, 1.0 / 64.0, 0.05]);
                if dice.one_in(12) {
                    own.fade_out();
                }
                still_in_menu ^= dice.one_in(12);
                own.late_update(still_in_menu, seconds);
                let sprites: Vec<String> = own.sprites.iter().copied().map(text).collect();
                answers.say(format_args!("{} {}", text(own.position.to_array()), sprites.join(" ")));
            }
        });
    }
}

use crate::health_handler::HealthHandler;

#[derive(Clone, Copy, Debug, Default)]
pub struct SetColorWhenDamaged {
    pub is_red: bool,
}

#[must_use]
pub fn shows_damage(since_damage: f32) -> bool {
    const SHOWS_FOR: f32 = 0.1;
    since_damage < SHOWS_FOR
}

impl SetColorWhenDamaged {
    pub(crate) fn update(&mut self, health: &HealthHandler) {
        self.is_red = shows_damage(health.since_damage);
    }

    #[must_use]
    pub fn sprite_color(self, start_color: [f32; 4]) -> [f32; 4] {
        const RED: [f32; 4] = [1.0, 0.0, 0.0, 1.0];
        if self.is_red { RED } else { start_color }
    }

    #[must_use]
    pub fn shared_material<M>(self, start_mat: M, red: M) -> M {
        if self.is_red { red } else { start_mat }
    }
}

#[cfg(test)]
mod tests {
    use super::{SetColorWhenDamaged, shows_damage};
    use crate::answers::compare;

    const SINCE_DAMAGE: [f32; 6] = [0.0, 0.05, 0.099_999_994, 0.1, 0.100_000_01, 5.0];

    #[test]
    fn a_wound_shows_as_long_as_in_the_game() {
        compare("SetColorWhenDamaged", |dice, told| {
            for sides in [1_000_000].into_iter().chain([5; 12]) {
                dice.roll(sides);
            }
            let has_sprite = dice.chance();
            let has_mesh = !has_sprite || dice.chance();
            let start_color = has_sprite.then(|| {
                let [red, green, blue] = [0; 3].map(|_| dice.roll(5) as f32 / 4.0);
                [red, green, blue, dice.roll(8) as f32 / 7.0]
            });
            for _ in 0..5 {
                let own = SetColorWhenDamaged { is_red: shows_damage(dice.of(&SINCE_DAMAGE)) };
                let color =
                    start_color.map(|start| own.sprite_color(start).map(|part| format!("{:08x}", part.to_bits())));
                let color = color.map_or_else(|| "no sprite".to_owned(), |color| color.join(","));
                told.say(format!("{color} {}", if has_mesh { own.shared_material(1, 2) } else { -1 }));
            }
        });
    }
}

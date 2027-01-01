use sf_maps::Part;

#[derive(Clone, Copy, Debug)]
pub struct BluntCollision<'a> {
    pub special_effect: &'a str,
    pub team: usize,
}

impl<'a> BluntCollision<'a> {
    pub fn of(parts: &'a [Part], team: usize) -> Option<Self> {
        parts.iter().find_map(|part| match part {
            Part::BluntCollision { special_effect } => Some(Self { special_effect, team }),
            _ => None,
        })
    }

    pub fn on_collision_enter(&self, has_a_body: bool, player_id: Option<usize>) -> Option<&'a str> {
        let is_another = player_id.is_some_and(|player| player != self.team);
        (has_a_body && is_another && !self.special_effect.is_empty()).then_some(self.special_effect)
    }
}

#[cfg(test)]
mod tests {
    use super::BluntCollision;
    use crate::answers::compare;

    #[test]
    fn a_blunt_thing_works_on_players_of_another_team() {
        compare("BluntCollision", |dice, told| {
            dice.roll(1_000_000);
            let special_effect = dice.of(&["", "Attach"]);
            let own = BluntCollision { special_effect, team: dice.of(&[99, 0, 1]) };
            for number in 0..8 {
                let (is_solid, is_a_player) = (dice.chance(), dice.chance());
                let player = is_a_player.then(|| dice.roll(2) as usize);
                if let Some(effect) = own.on_collision_enter(is_solid, player) {
                    told.say(format_args!("{effect} met {number}"));
                }
            }
        });
    }
}

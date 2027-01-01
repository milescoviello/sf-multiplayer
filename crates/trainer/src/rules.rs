use sf_game::{Game, MAX_PLAYERS, SingleWeaponUI, WeaponSelectionHandler, WeaponsSpawn};

use crate::settings::{FRAMES_A_SECOND, MatchSettings};

const HEALTH_CHOICES: [i32; 7] = [100, 200, 300, 1, 25, 50, 75];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pace {
    pub frames_a_second: f32,
    pub unevenness: f32,
}

impl Default for Pace {
    fn default() -> Self {
        Self { frames_a_second: FRAMES_A_SECOND, unevenness: 0.0 }
    }
}

impl Pace {
    fn draw(settings: &MatchSettings, random: &mut fastrand::Rng) -> Self {
        const MOST_UNEVEN: f32 = 0.4;
        if !happens(settings.share_with_another_frame_rate, random) {
            return Self::default();
        }
        let [slowest, fastest] = settings.frame_rates;
        let frames_a_second = slowest * (fastest / slowest).powf(random.f32());
        Self { frames_a_second, unevenness: MOST_UNEVEN * random.f32().powi(2) }
    }

    pub fn seconds_of_a_frame(&self, random: &mut fastrand::Rng) -> f32 {
        (1.0 + self.unevenness * (2.0 * random.f32() - 1.0)) / self.frames_a_second
    }

    pub fn frames_of_a_delay(&self, frames: usize) -> usize {
        (frames as f32 / FRAMES_A_SECOND * self.frames_a_second).round() as usize
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rules {
    pub health: i32,
    pub regenerates: bool,
    pub weapons_spawn: WeaponsSpawn,
    pub picks_up_with_full_hands: bool,
    pub weapons: Option<Vec<bool>>,
    pub delays: [usize; MAX_PLAYERS],
    pub pace: Pace,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            health: 100,
            regenerates: false,
            weapons_spawn: WeaponsSpawn::NORMAL,
            picks_up_with_full_hands: false,
            weapons: None,
            delays: [0; MAX_PLAYERS],
            pace: Pace::default(),
        }
    }
}

fn happens(share: f32, random: &mut fastrand::Rng) -> bool {
    random.f32() < share
}

impl Rules {
    pub fn draw(settings: &MatchSettings, weapons: usize, random: &mut fastrand::Rng) -> Self {
        let mut own = Self::default();
        if happens(settings.share_with_other_rules, random) {
            const SPAWNS: [WeaponsSpawn; 4] =
                [WeaponsSpawn::NORMAL, WeaponsSpawn::OFTEN, WeaponsSpawn::SELDOM, WeaponsSpawn::NEVER];
            own.health = HEALTH_CHOICES[random.usize(..HEALTH_CHOICES.len())];
            own.regenerates = happens(0.25, random);
            own.weapons_spawn = SPAWNS[random.usize(..SPAWNS.len())];
            own.picks_up_with_full_hands = happens(0.5, random);
            if happens(0.5, random) {
                let share = random.f32();
                let mut chosen: Vec<bool> = (0..weapons).map(|_| happens(share, random)).collect();
                if let Some(one) = chosen.get_mut(random.usize(..weapons.max(1))) {
                    *one = true;
                }
                own.weapons = Some(chosen);
            }
        }
        if happens(settings.share_with_delay, random) {
            own.delays = std::array::from_fn(|_| random.usize(..=settings.longest_delay_in_frames));
        }
        own.pace = Pace::draw(settings, random);
        own
    }

    pub fn of(game: &Game, pace: Pace) -> Self {
        let options = &game.options;
        let WeaponSelectionHandler { weapons, categories, .. } = &game.weapon_selection_handler;
        let is_on = |weapon: &SingleWeaponUI| {
            let mut own = categories.iter().filter(|own| own.category.eq_ignore_ascii_case(&weapon.category));
            weapon.is_locally_active && own.any(|own| own.is_active)
        };
        let weapons: Vec<bool> = weapons.iter().map(is_on).collect();
        Self {
            health: options.hp,
            regenerates: options.regen != 0,
            weapons_spawn: options.weapons_spawn,
            picks_up_with_full_hands: options.pickup != 0,
            weapons: weapons.contains(&false).then_some(weapons),
            delays: [0; MAX_PLAYERS],
            pace,
        }
    }

    pub fn apply(&self, game: &mut Game) -> Result<(), String> {
        (game.options.hp, game.options.regen) = (self.health, i32::from(self.regenerates));
        (game.options.weapons_spawn, game.options.pickup) =
            (self.weapons_spawn, i32::from(self.picks_up_with_full_hands));
        if let Some(chosen) = &self.weapons {
            let names = game.weapon_selection_handler.weapons.iter().map(|weapon| weapon.weapon_name.clone());
            let names: Vec<String> = names.collect();
            for (name, _) in names.iter().zip(chosen).filter(|(_, is_on)| !**is_on) {
                let done = game.weapon_selection_handler.on_single_weapon_toggle(name, false);
                done.ok_or_else(|| format!("the game has no weapon {name} to switch off"))?;
            }
        }
        if let Some([soonest, latest]) = self.weapons_spawn.first() {
            game.manager.random_weapon_counter = game.stage.random.between(soonest, latest);
        }
        Ok(())
    }

    pub fn share_of_weapons(&self) -> f32 {
        let Some(weapons) = &self.weapons else { return 1.0 };
        weapons.iter().filter(|is_on| **is_on).count() as f32 / weapons.len().max(1) as f32
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use sf_game::WeaponsSpawn;
    use sf_game::invented::files;

    use super::Rules;
    use crate::starts::Starts;

    #[test]
    fn the_rules_of_a_running_game_are_those_it_was_given() {
        let random = &mut fastrand::Rng::with_seed(3);
        let starts = Starts::new(&Arc::new(files()), &[(2, 1)], 1, random).expect("starts");
        let usual = starts.choose(2, random).expect("a fight");
        assert_eq!(Rules::of(&usual, Rules::default().pace), Rules::default());
        let weapons = usual.weapon_selection_handler.weapons.len();
        let others = Rules {
            health: 300,
            regenerates: true,
            weapons_spawn: WeaponsSpawn::OFTEN,
            picks_up_with_full_hands: true,
            weapons: Some((0..weapons).map(|weapon| weapon > 0).collect()),
            ..Rules::default()
        };
        let mut game = usual.clone();
        others.apply(&mut game).expect("rules");
        assert_eq!(Rules::of(&game, others.pace), others);
    }
}

use sf_game::{Game, MAX_PLAYERS, WeaponsSpawn};

use crate::settings::MatchSettings;

const HEALTH_CHOICES: [i32; 7] = [100, 200, 300, 1, 25, 50, 75];

#[derive(Clone, Debug, PartialEq)]
pub struct Rules {
    pub health: i32,
    pub regenerates: bool,
    pub weapons_spawn: WeaponsSpawn,
    pub picks_up_with_full_hands: bool,
    pub weapons: Option<Vec<bool>>,
    pub delays: [usize; MAX_PLAYERS],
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
        own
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

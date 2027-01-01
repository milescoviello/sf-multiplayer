use sf_characters::{CharacterStats, Fighter};
use sf_game::{Game, Happening};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Outcome {
    pub damage_dealt: f32,
    pub damage_taken: f32,
    pub kills: u32,
    pub deaths: u32,
    pub falls: u32,
    pub shots: u32,
    pub hits: u32,
    pub punches: u32,
    pub blocks: u32,
    pub weapons: u32,
    pub has_won: bool,
}

#[derive(Clone, Debug)]
pub struct Before {
    seats: Vec<(f32, CharacterStats)>,
}

pub fn fighter_in(game: &Game, seat: usize) -> &Fighter {
    &game.brawl.fighters[game.controller_handler.players[seat].fighter]
}

pub fn seat_of(game: &Game, fighter: usize) -> Option<usize> {
    game.controller_handler.players.iter().position(|player| player.fighter == fighter)
}

pub fn winner(game: &Game) -> Option<Option<usize>> {
    game.happened.iter().find_map(|happening| match happening {
        Happening::Won { winner, .. } => Some(winner.and_then(|fighter| seat_of(game, fighter))),
        _ => None,
    })
}

pub fn died_by_itself(game: &Game, seat: usize) -> bool {
    let fighter = fighter_in(game, seat);
    let own = game.controller_handler.players[seat].fighter;
    fighter.info.is_dead && fighter.controller.damager.is_none_or(|damager| damager == own)
}

impl Before {
    pub fn of(game: &Game) -> Self {
        let seats = (0..game.controller_handler.players.len()).map(|seat| {
            let fighter = fighter_in(game, seat);
            (fighter.health_handler.health, fighter.stats)
        });
        Self { seats: seats.collect() }
    }

    pub fn outcomes(&self, game: &Game) -> Vec<Outcome> {
        let mut outcomes = vec![Outcome::default(); self.seats.len()];
        let winner = winner(game).flatten();
        for (seat, (health, before)) in self.seats.iter().enumerate() {
            let fighter = fighter_in(game, seat);
            let stats = &fighter.stats;
            let more = |now: u32, before: u32| now.saturating_sub(before);
            let lost = (health.max(0.0) - fighter.health_handler.health.max(0.0)).max(0.0);
            let damager = fighter.controller.damager.and_then(|damager| seat_of(game, damager));
            if let Some(damager) = damager.filter(|damager| *damager != seat) {
                outcomes[damager].damage_dealt += lost;
            }
            outcomes[seat] = Outcome {
                damage_dealt: outcomes[seat].damage_dealt,
                damage_taken: lost,
                kills: more(stats.kills, before.kills),
                deaths: more(stats.deaths, before.deaths),
                falls: more(stats.falls, before.falls),
                shots: more(stats.bullets_shot, before.bullets_shot),
                hits: more(stats.bullets_hit, before.bullets_hit),
                punches: more(stats.punches_landed, before.punches_landed),
                blocks: more(stats.blocks, before.blocks),
                weapons: more(stats.weapons_picked_up, before.weapons_picked_up),
                has_won: winner == Some(seat),
            };
        }
        outcomes
    }
}

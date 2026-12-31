use sf_game::Game;
use sf_physics::BodyId;
use sf_physics::math::Vec3;

use crate::aim::living_enemies;
use crate::outcome::fighter_in;
use crate::paths::{Field, Ground, Way};
use crate::view::{View, hip, weapons_to_take};

const DECISIONS_BETWEEN_GROUNDS: usize = 30;
const DECISIONS_BETWEEN_FIELDS: usize = 4;
const MOST_WEAPONS: usize = 3;

#[derive(Clone, Default)]
pub struct Routes {
    decisions: usize,
    ground: Option<Ground>,
    to_players: Vec<Field>,
    to_weapons: Vec<(BodyId, Field)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ways {
    pub to_the_enemy: Option<Way>,
    pub to_a_weapon: Option<Way>,
    pub is_unsafe: bool,
}

fn place_of(game: &Game, body: BodyId) -> Vec3 {
    game.stage.scene.bodies[body].center_to_world.position
}

impl Routes {
    pub fn update(&mut self, game: &Game, view: &View) {
        if self.ground.is_none() || self.decisions.is_multiple_of(DECISIONS_BETWEEN_GROUNDS) {
            let scale = game.manager.last_applied_scale.max(0.1);
            self.ground = Some(Ground::of(&View::solids(game), &view.dangers, scale));
        }
        let weapons = weapons_to_take(&game.stage.scene, &game.brawl);
        let is_there = |body: &BodyId| weapons.iter().any(|(own, _)| own == body);
        let weapons_changed =
            self.to_weapons.iter().any(|(body, _)| !is_there(body)) || self.to_weapons.is_empty() != weapons.is_empty();
        if self.decisions.is_multiple_of(DECISIONS_BETWEEN_FIELDS) || weapons_changed {
            self.measure(game, weapons.into_iter().map(|(body, _)| body).collect());
        }
        self.decisions += 1;
    }

    fn measure(&mut self, game: &Game, mut weapons: Vec<BodyId>) {
        let Some(ground) = &self.ground else { return };
        let players = game.controller_handler.players.len();
        self.to_players = (0..players).map(|seat| ground.field_to(hip(game, seat).0)).collect();
        let nearest = |body: &BodyId| {
            let away = (0..players).map(|seat| (place_of(game, *body) - hip(game, seat).0).magnitude_squared());
            away.fold(f32::INFINITY, f32::min)
        };
        weapons.sort_by(|one, other| nearest(one).total_cmp(&nearest(other)));
        weapons.truncate(MOST_WEAPONS);
        self.to_weapons = weapons.into_iter().map(|body| (body, ground.field_to(place_of(game, body)))).collect();
    }

    pub fn ways(&self, game: &Game, seat: usize) -> Ways {
        let Some(ground) = &self.ground else { return Ways::default() };
        let from = hip(game, seat).0;
        let enemy = living_enemies(game, seat).first().copied();
        let weapons = self.to_weapons.iter().filter_map(|(_, field)| ground.way(field, from));
        Ways {
            to_the_enemy: enemy.and_then(|enemy| ground.way(self.to_players.get(enemy)?, from)),
            to_a_weapon: weapons.min_by(|one, other| one.length.total_cmp(&other.length)),
            is_unsafe: ground.is_unsafe(from),
        }
    }

    pub fn promise(&self, game: &Game, seat: usize) -> f32 {
        const OF_A_WEAPON: f32 = 0.15;
        const OF_A_WEAPON_NEARBY: f32 = 0.1;
        const OF_AN_UNSAFE_PLACE: f32 = -0.05;
        const LONGEST_WAY: f32 = 25.0;
        let fighter = fighter_in(game, seat);
        if fighter.info.is_dead {
            return 0.0;
        }
        let ways = self.ways(game, seat);
        let near = |way: Way| 1.0 - way.length.min(LONGEST_WAY) / LONGEST_WAY;
        let hands = match &fighter.held {
            Some(held) => {
                let most = game.brawl.anatomy.armory[held.weapon].settings.start_bullets.max(1) as f32;
                OF_A_WEAPON * (0.7 + 0.3 * (held.bullets_left() as f32 / most).clamp(0.0, 1.0))
            }
            None => ways.to_a_weapon.map_or(0.0, |way| OF_A_WEAPON_NEARBY * near(way)),
        };
        hands + if ways.is_unsafe { OF_AN_UNSAFE_PLACE } else { 0.0 }
    }
}

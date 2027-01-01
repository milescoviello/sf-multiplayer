use std::sync::Arc;

use sf_game::{Game, WeaponsSpawn};
use sf_physics::BodyId;
use sf_physics::math::Vec3;

use crate::aim::living_enemies;
use crate::outcome::fighter_in;
use crate::paths::{Field, Ground, Way};
use crate::view::{View, hip, weapons_to_take};
use crate::weapons::{how_good, is_worth_a_swap};

const DECISIONS_BETWEEN_GROUNDS: usize = 30;
const DECISIONS_BETWEEN_FIELDS: usize = 4;
const MOST_WEAPONS: usize = 3;
const FARTHEST: usize = 8;
const SKY: f32 = 11.0;

#[derive(Clone, Default)]
pub struct Routes {
    decisions: usize,
    ground: Option<Arc<Ground>>,
    keeps_its_ways: bool,
    to_players: Vec<Arc<Field>>,
    to_weapons: Vec<(usize, Arc<Field>)>,
    to_the_next_drop: Option<Arc<Field>>,
    next_drop_is_on_the_left: bool,
    weapons_given: Option<usize>,
    weapons: Vec<(BodyId, usize)>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ways {
    pub to_the_enemy: Option<Way>,
    pub to_a_weapon: Option<Way>,
    pub to_a_better_weapon: Option<Way>,
    pub to_the_next_drop: Option<Way>,
    pub is_unsafe: bool,
}

fn place_of(game: &Game, body: BodyId) -> Vec3 {
    game.stage.scene.bodies[body].center_to_world.position
}

impl Routes {
    pub fn keep_the_ways(&mut self) {
        self.keeps_its_ways = true;
    }

    pub fn update(&mut self, game: &Game, view: &View) {
        let is_due = self.decisions.is_multiple_of(DECISIONS_BETWEEN_GROUNDS) && !self.keeps_its_ways;
        if self.ground.is_none() || is_due {
            let scale = game.manager.last_applied_scale.max(0.1);
            self.ground = Some(Arc::new(Ground::of(&View::solids(game), &view.dangers, scale)));
        }
        let weapons = weapons_to_take(game);
        self.weapons_given.get_or_insert(weapons.len());
        for (body, _) in &weapons {
            const STILL_IN_THE_SKY: f32 = 7.0;
            let at = place_of(game, *body);
            if at.y > STILL_IN_THE_SKY * game.manager.last_applied_scale {
                self.next_drop_is_on_the_left = at.z > 0.0;
                if !self.weapons.iter().any(|(known, _)| known == body) {
                    self.weapons_given = self.weapons_given.map(|given| given + 1);
                }
            }
        }
        let is_due = self.decisions.is_multiple_of(DECISIONS_BETWEEN_FIELDS) && !self.keeps_its_ways;
        if is_due || self.weapons != weapons {
            self.weapons.clone_from(&weapons);
            self.measure(game, weapons);
        }
        self.decisions += 1;
    }

    fn measure(&mut self, game: &Game, mut weapons: Vec<(BodyId, usize)>) {
        let Some(ground) = &self.ground else { return };
        let players = game.controller_handler.players.len();
        self.to_players = (0..players).map(|seat| Arc::new(ground.field_to(hip(game, seat).0))).collect();
        let nearest = |body: &BodyId| {
            let away = (0..players).map(|seat| (place_of(game, *body) - hip(game, seat).0).magnitude_squared());
            away.fold(f32::INFINITY, f32::min)
        };
        weapons.sort_by(|(one, _), (other, _)| nearest(one).total_cmp(&nearest(other)));
        let drops = game.options.weapons_spawn != WeaponsSpawn::NEVER;
        // The game drops its weapons by turns to the right and to the left of the middle, up to 8 away from it.
        let side = if self.next_drop_is_on_the_left { -1.0 } else { 1.0 };
        let sky = SKY * game.manager.last_applied_scale;
        let places = || ground.field_to_high_places(sky, (0..=FARTHEST).map(|along| side * along as f32));
        self.to_the_next_drop = if drops { places().map(Arc::new) } else { None };
        let falls = weapons
            .into_iter()
            .filter_map(|(body, weapon)| Some((weapon, Arc::new(ground.field_to_the_fall(place_of(game, body))?))));
        self.to_weapons = falls.take(MOST_WEAPONS).collect();
    }

    pub fn ways(&self, game: &Game, seat: usize) -> Ways {
        let Some(ground) = &self.ground else { return Ways::default() };
        let from = hip(game, seat).0;
        let enemy = living_enemies(game, seat).first().copied();
        let held = fighter_in(game, seat).held.as_ref().map(|held| held.weapon);
        let nearest = |is_wanted: &dyn Fn(usize) -> bool| {
            let wanted = self.to_weapons.iter().filter(|(weapon, _)| is_wanted(*weapon));
            let ways = wanted.filter_map(|(_, field)| ground.way(field, from));
            ways.min_by(|one, other| one.length.total_cmp(&other.length))
        };
        Ways {
            to_the_enemy: enemy.and_then(|enemy| ground.way(self.to_players.get(enemy)?, from)),
            to_a_weapon: nearest(&|_| true),
            to_a_better_weapon: held.and_then(|held| nearest(&|lies| is_worth_a_swap(held, lies))),
            to_the_next_drop: self.to_the_next_drop.as_ref().and_then(|field| ground.way(field, from)),
            is_unsafe: ground.is_unsafe(from),
        }
    }

    pub fn nearest_weapon(&self, game: &Game, seat: usize) -> Option<Vec3> {
        let from = hip(game, seat).0;
        let places = self
            .weapons
            .iter()
            .filter(|(body, _)| game.stage.scene.is_here(*body))
            .map(|(body, _)| place_of(game, *body));
        places.min_by(|one, other| (*one - from).magnitude_squared().total_cmp(&(*other - from).magnitude_squared()))
    }

    pub fn weapons_given(&self) -> usize {
        self.weapons_given.unwrap_or_default()
    }

    pub fn leaves_a_weapon(&self, game: &Game, seat: usize) -> bool {
        fighter_in(game, seat).held.is_none() && !self.to_weapons.is_empty()
    }

    pub fn promise(&self, game: &Game, seat: usize) -> f32 {
        const OF_A_WEAPON: f32 = 0.5;
        const OF_A_WEAPON_NEARBY: f32 = 0.4;
        const OF_THE_NEXT_DROP: f32 = 0.2;
        const OF_AN_UNSAFE_PLACE: f32 = -0.05;
        const LONGEST_WAY: f32 = 25.0;
        let fighter = fighter_in(game, seat);
        if fighter.info.is_dead {
            return 0.0;
        }
        let ways = self.ways(game, seat);
        let near = |way: Way| 1.0 - way.length.min(LONGEST_WAY) / LONGEST_WAY;
        let of_the_next = ways.to_the_next_drop.map_or(0.0, |way| OF_THE_NEXT_DROP * near(way));
        let hands = fighter.held.as_ref().map_or_else(
            || ways.to_a_weapon.map_or(of_the_next, |way| OF_A_WEAPON_NEARBY * near(way)),
            |held| {
                let most = game.brawl.anatomy.armory[held.weapon].settings.start_bullets.max(1) as f32;
                let full = 0.7 + 0.3 * (held.bullets_left() as f32 / most).clamp(0.0, 1.0);
                OF_A_WEAPON * full * how_good(held.weapon)
            },
        );
        hands + if ways.is_unsafe { OF_AN_UNSAFE_PLACE } else { 0.0 }
    }
}

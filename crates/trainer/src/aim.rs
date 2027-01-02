use sf_characters::BulletState;
use sf_game::Game;
use sf_physics::math::{Vec3, vec3};
use sf_physics::script::direction;

use crate::outcome::fighter_in;
use crate::view::hip;

const FIXED_DIRECTIONS: usize = 8;
const PUNCHES_HIT_FOR: f32 = 0.2;
pub const TARGETS: usize = 3 + FIXED_DIRECTIONS;
pub const NEAREST_ENEMY: usize = 0;
pub const OTHER_ENEMY: usize = 1;
pub const BULLET: usize = 2;
pub const TO_THE_RIGHT: usize = TARGETS - FIXED_DIRECTIONS;
pub const STRAIGHT_UP: usize = TO_THE_RIGHT + FIXED_DIRECTIONS / 4;
pub const STRAIGHT_DOWN: usize = TO_THE_RIGHT + 3 * FIXED_DIRECTIONS / 4;
pub const TO_THE_LEFT: usize = TO_THE_RIGHT + FIXED_DIRECTIONS / 2;

pub fn direction_and_rest([across, up]: [f32; 2]) -> (usize, f32) {
    let step = 360.0 / FIXED_DIRECTIONS as f32;
    let degrees = up.atan2(across).to_degrees().rem_euclid(360.0);
    let direction = (degrees / step).round();
    (TO_THE_RIGHT + direction as usize % FIXED_DIRECTIONS, degrees - direction * step)
}

const THROWS: usize = TARGETS;
pub const DIRECTIONS: usize = THROWS + BULLET;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Aims {
    pub toward: [[f32; 2]; DIRECTIONS],
    pub has_reflexes: bool,
}

impl Aims {
    #[must_use]
    pub fn like_a_person(self) -> Self {
        Self { has_reflexes: false, ..self }
    }

    #[must_use]
    pub fn off_by(self, degrees: f32) -> Self {
        Self { toward: self.toward.map(|aim| turned(aim, degrees)), ..self }
    }
}

pub fn thrown_at(target: usize) -> usize {
    if target < BULLET { THROWS + target } else { target }
}

pub fn turned([across, up]: [f32; 2], degrees: f32) -> [f32; 2] {
    let (sine, cosine) = degrees.to_radians().sin_cos();
    [across * cosine - up * sine, across * sine + up * cosine]
}

pub fn living_enemies(game: &Game, seat: usize) -> Vec<usize> {
    let from = hip(game, seat).0;
    let players = game.controller_handler.players.len();
    let is_an_enemy = |other: &usize| *other != seat && !fighter_in(game, *other).info.is_dead;
    let mut found: Vec<usize> = (0..players).filter(is_an_enemy).collect();
    found.sort_by(|one, other| {
        let away = |seat: usize| (hip(game, seat).0 - from).magnitude_squared();
        away(*one).total_cmp(&away(*other))
    });
    found
}

fn where_it_will_be(game: &Game, seat: usize, from: Vec3, enemy: usize) -> Vec3 {
    const PUNCH_SECONDS: f32 = 0.08;
    const LONGEST_FLIGHT_SECONDS: f32 = 1.5;
    let (hip, velocity) = hip(game, enemy);
    let held = fighter_in(game, seat).held.as_ref();
    // Every weapon drops from the hand at the first hit on it, and a punch that aims at it does that one time in five more
    // often. For shots it makes no difference.
    let weapon = fighter_in(game, enemy).held.as_ref().filter(|_| held.is_none());
    let at = weapon.map_or(hip, |weapon| game.stage.scene.bodies[weapon.body()].center_to_world.position);
    let shot = held.and_then(|held| game.brawl.anatomy.armory[held.weapon].shot.as_ref());
    let Some(flight) = shot.and_then(|shot| shot.flights.first()).map(|flight| &flight.settings) else {
        return at + velocity * PUNCH_SECONDS;
    };
    let speed = flight.forward.speed.max(1.0);
    let seconds_to = |place: Vec3| ((place - from).magnitude() / speed).min(LONGEST_FLIGHT_SECONDS);
    let seconds = seconds_to(at + velocity * seconds_to(at));
    let fall = flight.gravity.map_or(0.0, |own| own.force * seconds + 0.5 * own.amount * seconds * seconds);
    at + velocity * seconds + vec3(0.0, fall, 0.0)
}

fn where_a_throw_meets(game: &Game, from: Vec3, enemy: usize) -> Vec3 {
    const THROW_SPEED: f32 = 33.0;
    const FALLS: f32 = 9.81;
    let (at, velocity) = hip(game, enemy);
    let seconds_to = |place: Vec3| (place - from).magnitude() / THROW_SPEED;
    let seconds = seconds_to(at + velocity * seconds_to(at));
    at + velocity * seconds + vec3(0.0, 0.5 * FALLS * seconds * seconds, 0.0)
}

fn nearest_bullet(game: &Game, seat: usize, from: Vec3) -> Option<(Vec3, Vec3)> {
    let own = game.controller_handler.players[seat].fighter;
    let volleys = game.brawl.volleys.iter().filter(|volley| volley.shooter != Some(own));
    let flying = volleys.flat_map(|volley| &volley.bullets).filter(|bullet| bullet.state != BulletState::Gone);
    let away = |at: Vec3| (at - from).magnitude_squared();
    let flying = flying.map(|bullet| (bullet.at, bullet.velocity()));
    flying.min_by(|(one, _), (other, _)| away(*one).total_cmp(&away(*other)))
}

// A block covers 40 degrees when it is rested and 12 when it was pressed again and again, which is all it ever was in sight of a
// gun. It can begin in the frame after a shot and turns the shot back for 0.3 seconds: pressed that late, bare hands lose 3.4
// instead of 4.9 health a second to a marksman.
pub fn against_what_comes(game: &Game, seat: usize) -> Option<[f32; 2]> {
    const ARRIVES_WITHIN: f32 = 0.25;
    const HALF_A_BODY: f32 = 1.3;
    const FIST_REACH: f32 = 3.5;
    let own = game.controller_handler.players[seat].fighter;
    let from = hip(game, seat).0;
    let swings = |enemy: &usize| is_punching(game, *enemy) && (hip(game, *enemy).0 - from).magnitude() < FIST_REACH;
    if let Some(enemy) = living_enemies(game, seat).into_iter().find(swings) {
        return Some(opposite(fighter_in(game, enemy).aim.forward));
    }
    let volleys = game.brawl.volleys.iter().filter(|volley| volley.shooter != Some(own));
    let flying = volleys.flat_map(|volley| &volley.bullets).filter(|bullet| bullet.state == BulletState::Flies);
    let arrivals = flying.filter_map(|bullet| {
        let (way, flight) = (from - bullet.at, bullet.velocity());
        let (speed, toward) = (flight.magnitude(), direction(flight));
        let seconds = (way.y * toward.y + way.z * toward.z) / speed.max(f32::MIN_POSITIVE);
        let beside = (way.y * toward.z - way.z * toward.y).abs();
        (beside < HALF_A_BODY && (0.0..ARRIVES_WITHIN).contains(&seconds)).then_some((seconds, toward))
    });
    arrivals.min_by(|one, other| one.0.total_cmp(&other.0)).map(|(_, toward)| opposite(toward))
}

// Whoever began a punch in the last 0.3 seconds cannot be hurt by one that began later: it bounces off. A fist arrives 0.05
// seconds after it began. Waiting until the enemy's punch is 0.25 seconds old won 2,241 to 1,741 fights against the same bot
// without; at 0.27 the enemy's next one is there first.
pub fn a_punch_would_bounce_off(game: &Game, seat: usize, target: usize) -> bool {
    const REACH: f32 = 3.2;
    const STILL_TURNS_PUNCHES_BACK: f32 = 0.25;
    let enemy = living_enemies(game, seat).first().copied().filter(|_| target <= OTHER_ENEMY);
    enemy.is_some_and(|enemy| {
        let (me, other) = (fighter_in(game, seat), fighter_in(game, enemy));
        let since = other.fighting.since_punch;
        let is_close = (hip(game, enemy).0 - hip(game, seat).0).magnitude() < REACH;
        is_close && other.held.is_none() && since < STILL_TURNS_PUNCHES_BACK && since < me.fighting.since_punch
    })
}

fn is_punching(game: &Game, seat: usize) -> bool {
    fighter_in(game, seat).fighting.since_punch < PUNCHES_HIT_FOR && !holds_a_gun(game, seat)
}

// What counts for a block is where the attacker aims, not where they stand: whoever punches upward to jump higher still hits. And
// they turn their aim while the fist is on its way. So a block follows it in every frame: 218 instead of 113 punches turned back
// in 100 fights, and the same bot beats itself without this 4,034 to 1,899.
pub fn guard(game: &Game, seat: usize, target: usize) -> Option<[f32; 2]> {
    let enemies = living_enemies(game, seat);
    let nearest = enemies.first().copied();
    let bullet = || nearest_bullet(game, seat, fighter_in(game, seat).aim.at()).map(|(_, velocity)| velocity);
    let flight = bullet().filter(|velocity| target == BULLET && velocity.magnitude_squared() > 1.0);
    if let Some(velocity) = flight {
        let speed = velocity.magnitude();
        return Some([velocity.z / speed, -velocity.y / speed]);
    }
    let enemy = match target {
        NEAREST_ENEMY | BULLET => nearest,
        OTHER_ENEMY => enemies.get(1).copied().or(nearest),
        _ => None,
    };
    enemy.map(|enemy| against(game, seat, enemy))
}

fn against(game: &Game, seat: usize, enemy: usize) -> [f32; 2] {
    const AIMS_AT_ME: f32 = 0.7;
    let other = fighter_in(game, enemy);
    let aim = &other.aim;
    let way = hip(game, seat).0 - aim.at();
    let length = way.y.hypot(way.z).max(f32::MIN_POSITIVE);
    let [up, along] = [way.y / length, way.z / length];
    let is_at_me = up * aim.forward.y + along * aim.forward.z > AIMS_AT_ME;
    if is_at_me || is_punching(game, enemy) { opposite(aim.forward) } else { [along, -up] }
}

fn opposite(forward: Vec3) -> [f32; 2] {
    [forward.z, -forward.y]
}

pub fn holds_a_gun(game: &Game, seat: usize) -> bool {
    let held = fighter_in(game, seat).held.as_ref();
    held.is_some_and(|held| game.brawl.anatomy.armory[held.weapon].settings.is_gun)
}

fn degrees_between(from: [f32; 2], to: [f32; 2]) -> f32 {
    (from[0] * to[1] - from[1] * to[0]).atan2(from[0] * to[0] + from[1] * to[1]).to_degrees()
}

// A block is compared with the aim at the moment a fist arrives, and the fist is pushed along the aim of each frame. An aim that
// jumps from one side of the block to the other flies straight on and is never met: 1,453 to 531 against the same bot without.
pub fn around_the_block(game: &Game, seat: usize, aim: [f32; 2], punches: bool) -> Option<[f32; 2]> {
    const DEGREES_PER_FORCE: f32 = 40.0;
    const SPARE_DEGREES: f32 = 6.0;
    const REACH: f32 = 3.5;
    const TOO_FAR_ASIDE: f32 = 75.0;
    let me = fighter_in(game, seat);
    let other = fighter_in(game, living_enemies(game, seat).first().copied()?);
    let is_on_its_way = punches || me.fighting.since_punch < PUNCHES_HIT_FOR;
    let meets_a_block = other.block_handler.is_blocking && (me.aim.at() - other.aim.at()).magnitude() < REACH;
    if me.held.is_some() || !is_on_its_way || !meets_a_block {
        return None;
    }
    let covers = DEGREES_PER_FORCE * other.block_handler.block_force + SPARE_DEGREES;
    let to_the_block = degrees_between(aim, opposite(other.aim.forward));
    if to_the_block.abs() > covers {
        return None;
    }
    let was_aside = degrees_between(aim, [-me.aim.forward.z, me.aim.forward.y]);
    let side = if was_aside > 0.0 { -covers } else { covers };
    let aside = [to_the_block + side, to_the_block - side];
    Some(turned(aim, if aside[0].abs() < TOO_FAR_ASIDE { aside[0] } else { aside[1] }))
}

pub fn aims(game: &Game, seat: usize) -> Aims {
    let from = fighter_in(game, seat).aim.at();
    let toward = |place: Vec3| {
        let (up, along) = (place.y - from.y, place.z - from.z);
        let length = up.hypot(along);
        if length > f32::EPSILON { [-along / length, up / length] } else { [1.0, 0.0] }
    };
    let mut aims = [[1.0, 0.0]; DIRECTIONS];
    let enemies = living_enemies(game, seat);
    if let Some(nearest) = enemies.first() {
        aims[NEAREST_ENEMY] = toward(where_it_will_be(game, seat, from, *nearest));
        let other = enemies.get(1).unwrap_or(nearest);
        aims[OTHER_ENEMY] = toward(where_it_will_be(game, seat, from, *other));
        aims[thrown_at(NEAREST_ENEMY)] = toward(where_a_throw_meets(game, from, *nearest));
        aims[thrown_at(OTHER_ENEMY)] = toward(where_a_throw_meets(game, from, *other));
    }
    let bullet = nearest_bullet(game, seat, from);
    aims[BULLET] = bullet.map_or(aims[NEAREST_ENEMY], |(at, _)| toward(at));
    for (direction, aim) in aims[TARGETS - FIXED_DIRECTIONS..TARGETS].iter_mut().enumerate() {
        let (sine, cosine) = (direction as f32 * std::f32::consts::TAU / FIXED_DIRECTIONS as f32).sin_cos();
        *aim = [cosine, sine];
    }
    Aims { toward: aims, has_reflexes: true }
}

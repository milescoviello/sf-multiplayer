use sf_characters::BulletState;
use sf_game::Game;
use sf_physics::math::{Vec3, vec3};

use crate::outcome::fighter_in;
use crate::view::hip;

const FIXED_DIRECTIONS: usize = 8;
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

const GUARDS: usize = BULLET + 1;
const THROWS: usize = TARGETS + GUARDS;
pub const DIRECTIONS: usize = THROWS + BULLET;
pub type Aims = [[f32; 2]; DIRECTIONS];

pub fn guard(target: usize) -> usize {
    if target < GUARDS { TARGETS + target } else { target }
}

pub fn thrown_at(target: usize) -> usize {
    if target < BULLET { THROWS + target } else { target }
}

pub fn guard_like_a_beginner(aims: &mut Aims) {
    aims.copy_within(..GUARDS, TARGETS);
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

// A block turns back what flies against its direction, wherever the enemy stands. Two who aim at each other's hip up close are 30
// degrees apart, and a block that was let go twice covers 12: 0.93 instead of 0.51 blocks a fight, 60.5 instead of 51.8 % won.
fn against(game: &Game, seat: usize, enemy: usize) -> [f32; 2] {
    const AIMS_AT_ME: f32 = 0.7;
    let aim = &fighter_in(game, enemy).aim;
    let way = hip(game, seat).0 - aim.at();
    let length = way.y.hypot(way.z).max(f32::MIN_POSITIVE);
    let [up, along] = [way.y / length, way.z / length];
    let is_at_me = up * aim.forward.y + along * aim.forward.z > AIMS_AT_ME;
    if is_at_me { [aim.forward.z, -aim.forward.y] } else { [along, -up] }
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
    if let Some(nearest) = enemies.first() {
        aims[guard(NEAREST_ENEMY)] = against(game, seat, *nearest);
        aims[guard(OTHER_ENEMY)] = against(game, seat, *enemies.get(1).unwrap_or(nearest));
    }
    let velocity = bullet.map(|(_, velocity)| velocity).filter(|velocity| velocity.magnitude_squared() > 1.0);
    aims[guard(BULLET)] = velocity.map_or(aims[guard(NEAREST_ENEMY)], |velocity| {
        let speed = velocity.magnitude();
        [velocity.z / speed, -velocity.y / speed]
    });
    aims
}

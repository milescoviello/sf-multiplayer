use sf_characters::BulletState;
use sf_game::Game;
use sf_physics::math::Vec3;

use crate::actions::{Choice, Trigger, nearest_offset};
use crate::aim::{
    BULLET, NEAREST_ENEMY, STRAIGHT_UP, TO_THE_LEFT, TO_THE_RIGHT, aims, direction_and_rest, living_enemies,
};
use crate::eyes::Eyes;
use crate::outcome::fighter_in;
use crate::view::{RAYS_AROUND, Ray, hip};

const PUNCH_REACH: f32 = 2.6;
const SWING_REACH: f32 = 3.5;
const COMFORTABLE_RANGE: f32 = 7.0;
const THROWING_RANGE: f32 = 10.0;
const BETWEEN_PUNCHES: f32 = 0.3;
const STEEP: f32 = 0.75;
const TOO_CLOSE_TO_GRAB: f32 = 2.0;
const SAFE_WITH_A_GUN: f32 = 8.0;
const FORWARD: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };
pub const LEFT: u8 = 1;
pub const RIGHT: u8 = 2;

fn length(away: Vec3) -> f32 {
    away.y.hypot(away.z)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Threat {
    Bullet,
    Enemy,
}

pub fn instinct(game: &Game, eyes: &Eyes, seat: usize) -> Choice {
    let enemy = living_enemies(game, seat).first().copied();
    let Some((enemy, view)) = enemy.zip(eyes.view()) else { return Choice::default() };
    let me = fighter_in(game, seat);
    let away = hip(game, enemy).0 - hip(game, seat).0;
    let distance = length(away);
    let settings = me.held.as_ref().map(|held| &game.brawl.anatomy.armory[held.weapon].settings);
    let holds_a_gun = settings.is_some_and(|settings| settings.is_gun);
    let reach = if settings.is_some() { SWING_REACH } else { PUNCH_REACH };
    let is_close = distance < reach;
    let ways = eyes.routes.ways(game, seat);
    let weapon = ways.to_a_weapon.or(ways.to_the_next_drop).filter(|_| me.held.is_none() && !is_close);
    let waits = ways.to_a_weapon.is_none() && weapon.is_some_and(|way| way.is_there);
    let way = weapon.or(ways.to_the_enemy).map_or([away.y, away.z], |way| way.toward);
    let wall = [LEFT, RIGHT].into_iter().find(|side| way[0] > STEEP && ahead(&view.rays[seat], *side).1);
    let across = wall.unwrap_or(if way[1] > 0.0 { LEFT } else { RIGHT });
    let back = if away.z > 0.0 { RIGHT } else { LEFT };
    let is_outgunned = holds_a_gun && !holds_gun(game, enemy);
    let backs_off = is_outgunned && distance < SAFE_WITH_A_GUN && !ahead(&view.rays[seat], back).0;
    let across = if backs_off { back } else { across };
    let (is_gap, is_wall) = ahead(&view.rays[seat], across);
    let is_clear = view.is_clear[seat][enemy];
    let is_ready = me.fighting.counter > settings.map_or(BETWEEN_PUNCHES, |settings| settings.cooldown);
    let has_the_last_bullet = holds_a_gun && me.held.as_ref().is_some_and(|held| held.bullets_left() <= 1);
    let throws = has_the_last_bullet && is_clear && distance < THROWING_RANGE;
    let threat = threat(game, seat, enemy, is_clear).filter(|_| me.held.is_none());
    // Only the first 0.3 seconds of a block turn a punch or a bullet back, so it is let go and begun again.
    let is_fresh = !me.block_handler.is_blocking || me.block_handler.since_block_start < 0.27;
    let blocks = threat.is_some() && is_fresh;
    // Punches in the direction of a run make it half again as fast: 19.0 instead of 12.6 in 1.5 seconds on seven maps.
    let sprints = me.held.is_none() && !is_close && !waits;
    let hits = is_clear && points_at(game, seat, distance) && !turns_shots_back(game, enemy);
    let climbs = me.held.is_none() && way[0] > STEEP && !waits;
    let grabs = grab(game, eyes, seat).filter(|_| distance > TOO_CLOSE_TO_GRAB);
    let attacks =
        if holds_a_gun { hits && !throws } else { is_ready && (is_close || sprints || climbs || grabs.is_some()) };
    let stays = holds_a_gun && is_clear && distance < COMFORTABLE_RANGE && !backs_off;
    let target = match threat {
        Some(Threat::Bullet) => BULLET,
        None if grabs.is_some() => grabs.map_or(NEAREST_ENEMY, |(target, _)| target),
        // A punch carries the body along: upward together with a jump it goes 4.9 high instead of 2.2, at every frame rate.
        None if climbs => STRAIGHT_UP,
        None if sprints && across == LEFT => TO_THE_LEFT,
        None if sprints => TO_THE_RIGHT,
        _ => NEAREST_ENEMY,
    };
    Choice([
        if stays || waits { 0 } else { across },
        0,
        u8::from(!waits && if climbs { is_ready || !me.info.is_grounded } else { is_wall || is_gap || way[0] > 0.5 }),
        u8::from(attacks && !blocks),
        u8::from(throws),
        u8::from(blocks),
        target as u8,
        grabs.filter(|_| threat.is_none()).map_or(0, |(_, offset)| offset as u8),
    ])
}

// A weapon is taken when something begins to touch it, and it is locked for its first second. Whoever stands on it by then
// never gets it. A hand counts as well, so a punch takes it from as far as the arm reaches.
fn grab(game: &Game, eyes: &Eyes, seat: usize) -> Option<(usize, usize)> {
    const ARM: f32 = 2.6;
    let me = fighter_in(game, seat);
    let weapon = eyes.routes.nearest_weapon(game, seat).filter(|_| me.held.is_none())?;
    let away = weapon - me.aim.at();
    if length(away) > ARM {
        return None;
    }
    let (target, rest) = direction_and_rest([-away.z, away.y]);
    Some((target, nearest_offset(rest)))
}

// 81 of 87 weapons were thrown away full, most within a quarter of a second, by a bot that was only ever charged for shots
// that missed.
pub fn may_throw(game: &Game, eyes: &Eyes, seat: usize) -> bool {
    const ALMOST_EMPTY: f32 = 0.2;
    let enemy = living_enemies(game, seat).first().copied();
    let Some((held, enemy)) = fighter_in(game, seat).held.as_ref().zip(enemy) else { return false };
    let most = game.brawl.anatomy.armory[held.weapon].settings.start_bullets.max(1) as f32;
    let is_spent = held.bullets_left() <= 1 || held.bullets_left() as f32 <= ALMOST_EMPTY * most;
    let distance = length(hip(game, enemy).0 - hip(game, seat).0);
    is_spent && distance < THROWING_RANGE && eyes.view().is_some_and(|view| view.is_clear[seat][enemy])
}

fn holds_gun(game: &Game, seat: usize) -> bool {
    let held = fighter_in(game, seat).held.as_ref();
    held.is_some_and(|held| game.brawl.anatomy.armory[held.weapon].settings.is_gun)
}

// A network that was charged for shots that missed passed on four of five good ones: the gun pointed at the enemy and was
// ready 14 % of the time it was held, and was fired in 3 %.
pub fn trigger(game: &Game, eyes: &Eyes, seat: usize) -> Trigger {
    const HALF_A_LEAP: f32 = 1.5;
    const CLOSE_ENOUGH_DEGREES: f32 = 9.0;
    let me = fighter_in(game, seat);
    let enemy = living_enemies(game, seat).first().copied().filter(|_| holds_gun(game, seat));
    let Some((held, enemy)) = me.held.as_ref().zip(enemy) else { return Trigger::Free };
    let distance = length(hip(game, enemy).0 - hip(game, seat).0);
    let is_clear = eyes.view().is_none_or(|view| view.is_clear[seat][enemy]);
    let points = points_within(game, seat, HALF_A_LEAP.atan2(distance).max(CLOSE_ENOUGH_DEGREES.to_radians()));
    let is_ready = me.fighting.counter > game.brawl.anatomy.armory[held.weapon].settings.cooldown;
    if !is_clear || !points || turns_shots_back(game, enemy) {
        Trigger::Rests
    } else if is_ready {
        Trigger::IsPulled
    } else {
        Trigger::Free
    }
}

fn points_at(game: &Game, seat: usize, distance: f32) -> bool {
    const HALF_A_BODY: f32 = 0.7;
    const SURE_ENOUGH_DEGREES: f32 = 3.0;
    points_within(game, seat, HALF_A_BODY.atan2(distance).max(SURE_ENOUGH_DEGREES.to_radians()))
}

fn points_within(game: &Game, seat: usize, radians: f32) -> bool {
    let me = fighter_in(game, seat);
    let Some(held) = &me.held else { return false };
    let barrel = game.stage.scene.bodies[held.body()].pose().rotation.rotate(FORWARD);
    let [across, up] = aims(game, seat)[NEAREST_ENEMY];
    let turned = (up * -barrel.z - across * barrel.y).atan2(across * -barrel.z + up * barrel.y).abs();
    turned < radians
}

fn turns_shots_back(game: &Game, enemy: usize) -> bool {
    const FRESH: f32 = 0.3;
    let block = &fighter_in(game, enemy).block_handler;
    block.is_blocking && block.since_block_start < FRESH
}

fn threat(game: &Game, seat: usize, enemy: usize, is_clear: bool) -> Option<Threat> {
    const HITS_WITHIN_SECONDS: f32 = 0.25;
    const TOWARD_ME: f32 = 0.95;
    const PUNCH_JUST_BEGAN: f32 = 0.12;
    const AIMS_AT_ME: f32 = 0.97;
    const GUN_REACH: f32 = 20.0;
    let from = hip(game, seat).0;
    let own = game.controller_handler.players[seat].fighter;
    let volleys = game.brawl.volleys.iter().filter(|volley| volley.shooter != Some(own));
    let flying = volleys.flat_map(|volley| &volley.bullets).filter(|bullet| bullet.state == BulletState::Flies);
    let will_hit = |at: Vec3, velocity: Vec3| {
        let way = from - at;
        let (distance, speed) = (length(way), length(velocity));
        let toward = (way.y * velocity.y + way.z * velocity.z) / (distance * speed).max(f32::MIN_POSITIVE);
        toward > TOWARD_ME && distance < speed * HITS_WITHIN_SECONDS
    };
    if flying.into_iter().any(|bullet| will_hit(bullet.at, bullet.velocity())) {
        return Some(Threat::Bullet);
    }
    let other = fighter_in(game, enemy);
    let way = from - hip(game, enemy).0;
    let distance = length(way);
    let settings = other.held.as_ref().map(|held| &game.brawl.anatomy.armory[held.weapon].settings);
    let is_threat = if settings.is_some_and(|settings| settings.is_gun) {
        let aim = other.aim.forward;
        let toward = (way.y * aim.y + way.z * aim.z) / distance.max(f32::MIN_POSITIVE);
        is_clear && toward > AIMS_AT_ME && distance < GUN_REACH && other.fighting.counter > 0.0
    } else {
        distance < SWING_REACH && other.fighting.since_punch < PUNCH_JUST_BEGAN
    };
    is_threat.then_some(Threat::Enemy)
}

pub fn ahead(rays: &[Ray], across: u8) -> (bool, bool) {
    const WALL_IS_NEAR: f32 = 1.5;
    const DEEPEST_STEP: f32 = 8.0;
    let quarter = RAYS_AROUND / 4;
    let (level, down) = if across == LEFT { (quarter, 2 * quarter - 1) } else { (3 * quarter, 2 * quarter + 1) };
    (rays[down].distance > DEEPEST_STEP || rays[down].is_deadly, rays[level].distance < WALL_IS_NEAR)
}

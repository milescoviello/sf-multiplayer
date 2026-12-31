use sf_characters::BulletState;
use sf_game::Game;
use sf_physics::math::Vec3;

use crate::actions::Choice;
use crate::aim::{BULLET, NEAREST_ENEMY, STRAIGHT_DOWN, TO_THE_LEFT, TO_THE_RIGHT, aims, living_enemies};
use crate::eyes::Eyes;
use crate::outcome::fighter_in;
use crate::view::{RAYS_AROUND, Ray, hip};

const PUNCH_REACH: f32 = 2.6;
const SWING_REACH: f32 = 3.5;
const COMFORTABLE_RANGE: f32 = 7.0;
const THROWING_RANGE: f32 = 10.0;
const BETWEEN_PUNCHES: f32 = 0.3;
const STEEP: f32 = 0.75;
const FORWARD: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };
const LEFT: u8 = 1;
const RIGHT: u8 = 2;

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
    let weapon = ways.to_a_weapon.filter(|_| me.held.is_none() && !is_close);
    let way = weapon.or(ways.to_the_enemy).map_or([away.y, away.z], |way| way.toward);
    let across = if way[1] > 0.0 { LEFT } else { RIGHT };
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
    let sprints = me.held.is_none() && !is_close;
    let hits = is_clear && points_at(game, seat, distance) && !turns_shots_back(game, enemy);
    let climbs = me.held.is_none() && way[0] > STEEP;
    let attacks = if holds_a_gun { hits && !throws } else { is_ready && (is_close || sprints || climbs) };
    let stays = holds_a_gun && is_clear && distance < COMFORTABLE_RANGE;
    let target = match threat {
        Some(Threat::Bullet) => BULLET,
        // A punch at the ground carries a jump to 6.2 instead of 2.8.
        None if climbs => STRAIGHT_DOWN,
        None if sprints && across == LEFT => TO_THE_LEFT,
        None if sprints => TO_THE_RIGHT,
        _ => NEAREST_ENEMY,
    };
    Choice([
        if stays { 0 } else { across },
        0,
        u8::from(is_wall || is_gap || way[0] > 0.5),
        u8::from(attacks && !blocks),
        u8::from(throws),
        u8::from(blocks),
        target as u8,
        0,
    ])
}

fn points_at(game: &Game, seat: usize, distance: f32) -> bool {
    const HALF_A_BODY: f32 = 0.7;
    const SURE_ENOUGH_DEGREES: f32 = 3.0;
    let me = fighter_in(game, seat);
    let Some(held) = &me.held else { return false };
    let barrel = game.stage.scene.bodies[held.body()].pose().rotation.rotate(FORWARD);
    let [across, up] = aims(game, seat)[NEAREST_ENEMY];
    let turned = (up * -barrel.z - across * barrel.y).atan2(across * -barrel.z + up * barrel.y).abs();
    turned < HALF_A_BODY.atan2(distance).max(SURE_ENOUGH_DEGREES.to_radians())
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

fn ahead(rays: &[Ray], across: u8) -> (bool, bool) {
    const WALL_IS_NEAR: f32 = 1.5;
    const DEEPEST_STEP: f32 = 8.0;
    let quarter = RAYS_AROUND / 4;
    let (level, down) = if across == LEFT { (quarter, 2 * quarter - 1) } else { (3 * quarter, 2 * quarter + 1) };
    (rays[down].distance > DEEPEST_STEP || rays[down].is_deadly, rays[level].distance < WALL_IS_NEAR)
}

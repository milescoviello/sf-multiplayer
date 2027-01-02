use sf_characters::BulletState;
use sf_game::Game;
use sf_physics::math::Vec3;

use crate::actions::{Choice, Trigger, nearest_offset};
use crate::aim::{
    BULLET, NEAREST_ENEMY, OTHER_ENEMY, STRAIGHT_DOWN, STRAIGHT_UP, TO_THE_LEFT, TO_THE_RIGHT, aims,
    direction_and_rest, holds_a_gun, living_enemies,
};
use crate::dodge::dodge;
use crate::eyes::Eyes;
use crate::outcome::fighter_in;
use crate::routes::Ways;
use crate::view::{RAYS_AROUND, Ray, View, barrel_of_the_gun, hip};
use crate::weapons::{is_thrown_within, kicks, swings_carry};

const PUNCH_REACH: f32 = 2.6;
const SWING_REACH: f32 = 3.5;
const COMFORTABLE_RANGE: f32 = 7.0;
const THROWING_RANGE: f32 = 10.0;
const BETWEEN_PUNCHES: f32 = 0.3;
// The button stays pressed for the whole decision, so a punch or a shot begins as soon as it can. With a wait for the next
// decision the instinct won 67.7 instead of 69.3 % of 12,000 fights.
const A_DECISION: f32 = 1.0 / 30.0;
const STEEP: f32 = 0.75;
const TOO_CLOSE_TO_GRAB: f32 = 2.0;
const SAFE_WITH_A_GUN: f32 = 8.0;
const SAFE_WHILE_HELPLESS: f32 = 5.0;
const LETS_GO_AFTER: f32 = 0.27;
pub const LEFT: u8 = 1;
pub const RIGHT: u8 = 2;

pub fn length(away: Vec3) -> f32 {
    away.y.hypot(away.z)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Threat {
    Bullet,
    Enemy { target: usize },
}

fn enemies_to_aim_at(game: &Game, seat: usize) -> impl Iterator<Item = (usize, usize)> {
    [NEAREST_ENEMY, OTHER_ENEMY].into_iter().zip(living_enemies(game, seat))
}

fn away(game: &Game, seat: usize, enemy: usize) -> f32 {
    length(hip(game, enemy).0 - hip(game, seat).0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drive {
    WhatHelpsMost,
    ToTheEnemy,
    AwayFromTheEnemy,
    Upward,
    OnGuard,
    FromTheAir,
    UpOnTheRecoil,
    ToTheEnemyOnTheRecoil,
    AwayOnTheRecoil,
}

impl Drive {
    pub fn rides_the_recoil(self) -> bool {
        matches!(self, Self::UpOnTheRecoil | Self::ToTheEnemyOnTheRecoil | Self::AwayOnTheRecoil)
    }
}

pub fn instinct(game: &Game, eyes: &Eyes, seat: usize) -> Choice {
    driven(Drive::WhatHelpsMost, game, eyes, seat)
}

pub fn driven(drive: Drive, game: &Game, eyes: &Eyes, seat: usize) -> Choice {
    let Some(view) = eyes.view() else { return Choice::default() };
    let Some((aims_at, enemy)) = nearest_in_the_line_of_fire(game, view, seat) else { return Choice::default() };
    let me = fighter_in(game, seat);
    let away = hip(game, enemy).0 - hip(game, seat).0;
    let distance = length(away);
    let settings = me.held.as_ref().map(|held| &game.brawl.anatomy.armory[held.weapon].settings);
    let has_a_gun = settings.is_some_and(|settings| settings.is_gun);
    let reach = if settings.is_some() { SWING_REACH } else { PUNCH_REACH };
    let is_close = distance < reach;
    let ways = eyes.routes.ways(game, seat);
    let goes_all_in = drive == Drive::WhatHelpsMost && distance < within_reach_while_helpless(game, enemy);
    let back = if away.z > 0.0 { RIGHT } else { LEFT };
    let flees = drive == Drive::WhatHelpsMost
        && is_helpless(game, seat)
        && distance < SAFE_WHILE_HELPLESS
        && !ahead(&view.rays[seat], back).0;
    let drive = if flees { Drive::AwayFromTheEnemy } else { drive };
    let wants_a_weapon = drive == Drive::WhatHelpsMost && me.held.is_none() && !is_close && !goes_all_in;
    let better = ways.to_a_better_weapon.filter(|_| drive == Drive::WhatHelpsMost && swaps_for(game, &ways, seat));
    let weapon = ways.to_a_weapon.or(ways.to_the_next_drop).filter(|_| wants_a_weapon).or(better);
    let waits = ways.to_a_weapon.is_none() && weapon.is_some_and(|way| way.is_there) || drive == Drive::OnGuard;
    let way = match drive {
        Drive::AwayFromTheEnemy | Drive::AwayOnTheRecoil => [0.0, -away.z],
        Drive::Upward => [1.0, 0.1 * away.z.signum()],
        _ => weapon.or(ways.to_the_enemy).map_or([away.y, away.z], |way| way.toward),
    };
    let wall = [LEFT, RIGHT].into_iter().find(|side| way[0] > STEEP && ahead(&view.rays[seat], *side).1);
    let across = wall.unwrap_or(if way[1] > 0.0 { LEFT } else { RIGHT });
    let has_the_only_gun = has_a_gun && !holds_a_gun(game, enemy);
    let backs_off = has_the_only_gun && distance < SAFE_WITH_A_GUN && !ahead(&view.rays[seat], back).0;
    let across = if backs_off && better.is_none() { back } else { across };
    let stops = is_before_a_beam(game, view, seat, across);
    let (is_gap, is_wall) = ahead(&view.rays[seat], across);
    let is_clear = if has_a_gun { view.has_a_line_of_fire[seat][enemy] } else { view.is_clear[seat][enemy] };
    let is_ready = me.fighting.counter + A_DECISION > settings.map_or(BETWEEN_PUNCHES, |settings| settings.cooldown);
    let throws = may_throw(game, eyes, seat);
    let sees_a_gun = gunner_in_sight(game, view, seat)
        .filter(|(_, gunner)| !goes_all_in || *gunner != enemy)
        .map(|(target, _)| Threat::Enemy { target });
    let threat = threat(game, seat, enemy, is_clear).and_then(|threat| match threat {
        Threat::Bullet => Some(Threat::Bullet),
        Threat::Enemy { .. } => (!goes_all_in).then_some(Threat::Enemy { target: aims_at }),
    });
    let expects_one = (drive == Drive::OnGuard).then_some(Threat::Enemy { target: aims_at });
    let threat = threat.or(sees_a_gun).or(expects_one).filter(|_| me.held.is_none());
    // Only the first 0.3 seconds of a block turn a punch or a bullet back, so it is let go and begun again.
    let is_fresh = !me.block_handler.is_blocking || me.block_handler.since_block_start < LETS_GO_AFTER;
    // Struck from behind the block that meets a punch, 64 % of 2,400 fights are won, with the block alone 60.5 %. A block with
    // every punch wears it out: 54 %.
    let strikes_back = threat.is_some() && is_fresh && is_ready && is_close;
    let blocks = threat.is_some() && is_fresh;
    // Punches in the direction of a run make it half again as fast: 19.0 instead of 12.6 in 1.5 seconds on seven maps.
    let is_driven = me.held.is_none() || swings_carry(game, seat);
    let sprints = is_driven && !is_close && !waits && !stops;
    let hits = trigger(game, eyes, seat) != Trigger::Rests;
    let climbs = is_driven && way[0] > STEEP && !waits;
    let leaps = is_driven && is_gap && !is_close && !waits && !stops;
    // A block pulls the hands to the aim, and the body with them: a jump with punches and blocks straight up, all begun at once,
    // goes 7.0 high, without the block 5.2, and a plain one 2.9. Over pits it lands more often than punches along the run.
    let soars = (climbs || leaps) && threat.is_none() && (is_ready || !me.info.is_grounded);
    let grabs = grab(game, eyes, seat).filter(|_| distance > TOO_CLOSE_TO_GRAB);
    let attacks = if has_a_gun {
        hits && !throws
    } else {
        is_ready && !throws && (is_close || sprints || climbs || grabs.is_some())
    };
    let rides = drive.rides_the_recoil() && kicks(game, seat);
    let stays = better.is_none()
        && has_a_gun
        && is_clear
        && distance < COMFORTABLE_RANGE
        && !backs_off
        && drive == Drive::WhatHelpsMost;
    let target = match threat {
        _ if rides && drive == Drive::UpOnTheRecoil => STRAIGHT_DOWN,
        _ if rides && across == LEFT => TO_THE_RIGHT,
        _ if rides => TO_THE_LEFT,
        Some(Threat::Bullet) => BULLET,
        Some(Threat::Enemy { target }) => target,
        None if grabs.is_some() => grabs.map_or(NEAREST_ENEMY, |(target, _)| target),
        None if climbs || leaps => STRAIGHT_UP,
        None if sprints && across == LEFT => TO_THE_LEFT,
        None if sprints => TO_THE_RIGHT,
        None => aims_at,
    };
    let choice = Choice([
        if stays || waits || stops { 0 } else { across },
        0,
        u8::from(
            drive == Drive::FromTheAir
                || drive.rides_the_recoil()
                || !waits
                    && !stops
                    && if climbs { is_ready || !me.info.is_grounded } else { is_wall || is_gap || way[0] > 0.5 },
        ),
        u8::from(if rides { is_ready } else { attacks && !blocks || strikes_back || soars }),
        u8::from(throws && !rides),
        u8::from(blocks || soars && me.held.is_none()),
        target as u8,
        grabs.filter(|_| threat.is_none()).map_or(0, |(_, offset)| offset as u8),
    ]);
    if rides { choice } else { dodge(game, view, seat, choice) }
}

// A punch that is blocked takes its owner the punches and the blocks for 1.5 seconds, and whoever is thrown to the ground has none
// either. Going for them at once instead of for a weapon wins 74.0 instead of 70.5 % of 9,000 fights.
fn within_reach_while_helpless(game: &Game, enemy: usize) -> f32 {
    const COMES_CLOSER_PER_SECOND: f32 = 10.0;
    let other = fighter_in(game, enemy);
    let until_it_blocks = if other.held.is_none() { -other.fighting.counter } else { 0.0 };
    let helpless_for = until_it_blocks.max(-other.info.since_fallen);
    if helpless_for > 0.0 { PUNCH_REACH + COMES_CLOSER_PER_SECOND * helpless_for } else { 0.0 }
}

// Running from the enemy until the own punches are back wins 76.9 instead of 73.4 % of 9,000 fights, and only 74.7 % when it also
// runs over pits: twice as many falls.
fn is_helpless(game: &Game, seat: usize) -> bool {
    const ALMOST_BACK: f32 = -0.1;
    let me = fighter_in(game, seat);
    me.held.is_none() && me.fighting.counter < ALMOST_BACK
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

fn nearest_in_the_line_of_fire(game: &Game, view: &View, seat: usize) -> Option<(usize, usize)> {
    let mut enemies = enemies_to_aim_at(game, seat);
    enemies.find(|(_, enemy)| view.has_a_line_of_fire[seat][*enemy]).or_else(|| enemies_to_aim_at(game, seat).next())
}

fn gunner_in_sight(game: &Game, view: &View, seat: usize) -> Option<(usize, usize)> {
    enemies_to_aim_at(game, seat).find(|(_, enemy)| view.has_a_line_of_fire[*enemy][seat])
}

// Bare hands against a loaded gun: 58 % of 2,400 fights won with one block after the other until it is close, 54 % with
// blocks only once the gun points here, 41 % by running at it. A block let go cannot begin again for 0.3 seconds, so a bot
// that decided anew each time pressed it 57 % of the time and blocked 29 %.
pub fn guards_against(game: &Game, eyes: &Eyes, seat: usize) -> Option<u8> {
    const PUNCHES_WITHIN: f32 = 3.0;
    let me = fighter_in(game, seat);
    let block = &me.block_handler;
    let is_fresh = !block.is_blocking || block.since_block_start < LETS_GO_AFTER;
    let is_in_a_brawl =
        enemies_to_aim_at(game, seat).next().is_none_or(|(_, enemy)| away(game, seat, enemy) < PUNCHES_WITHIN);
    if me.held.is_some() || !is_fresh || is_in_a_brawl {
        return None;
    }
    gunner_in_sight(game, eyes.view()?, seat).map(|(target, _)| target as u8)
}

// Whoever holds a weapon cannot block, and no block stops a throw: 55 damage, from under 5 nearly every time. A bot that may
// throw from anywhere throws 81 of 87 away.
pub fn may_throw(game: &Game, eyes: &Eyes, seat: usize) -> bool {
    is_at_a_better_weapon(game, eyes, seat) || may_hit_with_a_throw(game, eyes, seat)
}

fn swaps_for(game: &Game, ways: &Ways, seat: usize) -> bool {
    const SAFE_FROM: f32 = 5.0;
    const WORTH_A_WAY_OF: f32 = 12.0;
    let nearest = living_enemies(game, seat).first().map_or(f32::INFINITY, |enemy| away(game, seat, *enemy));
    ways.to_a_better_weapon.is_some_and(|way| way.length < WORTH_A_WAY_OF.min(nearest)) && nearest > SAFE_FROM
}

// Only an empty hand takes a weapon, and it takes what it touches.
fn is_at_a_better_weapon(game: &Game, eyes: &Eyes, seat: usize) -> bool {
    const ALMOST_THERE: f32 = 2.5;
    let ways = eyes.routes.ways(game, seat);
    swaps_for(game, &ways, seat) && ways.to_a_better_weapon.is_some_and(|way| way.length < ALMOST_THERE)
}

fn may_hit_with_a_throw(game: &Game, eyes: &Eyes, seat: usize) -> bool {
    const ALMOST_EMPTY: f32 = 0.2;
    let Some((held, view)) = fighter_in(game, seat).held.as_ref().zip(eyes.view()) else { return false };
    let most = game.brawl.anatomy.armory[held.weapon].settings.start_bullets.max(1) as f32;
    let is_spent = held.bullets_left() <= 1 || held.bullets_left() as f32 <= ALMOST_EMPTY * most;
    let reach = if is_spent { THROWING_RANGE } else { is_thrown_within(held.weapon, eyes.shots_come_back_to(seat)) };
    enemies_to_aim_at(game, seat).any(|(_, enemy)| view.is_clear[seat][enemy] && away(game, seat, enemy) < reach)
}

// A network that was charged for shots that missed passed on four of five good ones: the gun pointed at the enemy and was
// ready 14 % of the time it was held, and was fired in 3 %.
pub fn trigger(game: &Game, eyes: &Eyes, seat: usize) -> Trigger {
    const HALF_A_LEAP: f32 = 1.5;
    const CLOSE_ENOUGH_DEGREES: f32 = 9.0;
    const HARD: f32 = 50.0;
    const ENDS_BEFORE: f32 = 1.5;
    const NOTHING_HAPPENED_FOR: f32 = 7.0;
    let me = fighter_in(game, seat);
    let Some((held, view)) = me.held.as_ref().zip(eyes.view()).filter(|_| holds_a_gun(game, seat)) else {
        return Trigger::Free;
    };
    let comes_back_hard = damage_of_a_shot(game, held.weapon) > HARD;
    let will_hit = |(target, enemy): (usize, usize)| {
        let limit = HALF_A_LEAP.atan2(away(game, seat, enemy)).max(CLOSE_ENOUGH_DEGREES.to_radians());
        // Somebody who blocks as a bot does sends nearly every shot back: of 6,400 fights that began with one of eight guns 47.2 %
        // were won. With shots only at who cannot block 52.6, but against somebody who never blocks 66.9 instead of 82.6. So what
        // came back so far decides, 51.9 and 82.4 %. A person covered the gun with a fresh block 21 % of the time.
        let nothing_happens = seconds_without_a_wound(game, [seat, enemy]) > NOTHING_HAPPENED_FOR;
        let waits_for_a_gap = comes_back_hard || eyes.shots_come_back_to(seat) && !nothing_happens;
        let comes_back = if waits_for_a_gap { can_block(game, enemy, seat) } else { turns_shots_back(game, enemy) };
        // The line to the enemy can be free while the barrel, 9 degrees off or ahead of somebody who falls, points at the floor.
        // Without that look 20 instead of 27 % of the shots hit, and 4.7 instead of 4.3 % of 14,400 fights with a gun are lost.
        let gets_there = view.barrel_reaches[seat] + ENDS_BEFORE > away(game, seat, enemy);
        // The bullet that breaks the ice stops there, so in a fight it is a wasted one: 7.2 instead of 4.0 % lost. But ice can keep
        // two apart for good: without such shots 37 of 282 fights on one map never ended, with them after 7 seconds 7.
        let has_to_break_the_ice = view.only_ice_is_between[seat][enemy] && nothing_happens;
        let is_open = view.has_a_line_of_fire[seat][enemy] && gets_there || has_to_break_the_ice;
        is_open && !comes_back && points_within(game, seat, target, limit)
    };
    if !enemies_to_aim_at(game, seat).any(will_hit) {
        Trigger::Rests
    } else if me.fighting.counter + A_DECISION > game.brawl.anatomy.armory[held.weapon].settings.cooldown {
        Trigger::IsPulled
    } else {
        Trigger::Free
    }
}

fn seconds_without_a_wound(game: &Game, seats: [usize; 2]) -> f32 {
    let since =
        seats.map(|seat| &fighter_in(game, seat).health_handler).map(|own| own.since_damage.min(own.since_spawn));
    since[0].min(since[1])
}

fn points_within(game: &Game, seat: usize, target: usize, radians: f32) -> bool {
    let Some(barrel) = barrel_of_the_gun(game, seat) else { return false };
    let [across, up] = aims(game, seat).toward[target];
    let turned = (up * -barrel.z - across * barrel.y).atan2(across * -barrel.z + up * barrel.y).abs();
    turned < radians
}

fn damage_of_a_shot(game: &Game, weapon: usize) -> f32 {
    let shot = game.brawl.anatomy.armory[weapon].shot.as_ref();
    shot.map_or(0.0, |shot| shot.flights.iter().map(|flight| flight.settings.collision.damage).sum())
}

// A blocked shot flies back with all its damage. The sawed-off shotgun won 45 % of its fights and cost its own bot 41 health in
// each; fired only at someone who cannot block it wins 66 % and costs 9.
fn can_block(game: &Game, enemy: usize, against: usize) -> bool {
    const COVERS: f32 = 0.7;
    let other = fighter_in(game, enemy);
    let way = hip(game, against).0 - hip(game, enemy).0;
    let faces = (way.y * other.aim.forward.y + way.z * other.aim.forward.z) / length(way).max(f32::MIN_POSITIVE);
    other.held.is_none() && other.fighting.counter >= 0.0 && other.info.since_fallen > 0.0 && faces > COVERS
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
    is_threat.then_some(Threat::Enemy { target: NEAREST_ENEMY })
}

// A laser stops no ray, and nobody jumps over one that reaches from the knee to the head. Stopping before it instead of running on
// cut the deaths without an enemy from 62 to 31 % on one map of lasers. Running from one that moves made it worse, 52 to 63 %.
fn is_before_a_beam(game: &Game, view: &View, seat: usize, across: u8) -> bool {
    const FROM_THE_KNEE: f32 = -0.5;
    const TO_THE_HEAD: f32 = 1.1;
    const REACHES: f32 = 1.2;
    const SECONDS_TO_STOP: f32 = 0.3;
    const STANDS_BELOW: f32 = 2.0;
    let (from, velocity) = hip(game, seat);
    let side = if across == LEFT { 1.0 } else { -1.0 };
    let reach = REACHES + (side * velocity.z).max(0.0) * SECONDS_TO_STOP;
    let stands = view.dangers.iter().filter(|danger| danger.is_on && length(danger.velocity) < STANDS_BELOW);
    stands
        .map(|danger| danger.nearest_to(from) - from)
        .any(|away| (FROM_THE_KNEE..TO_THE_HEAD).contains(&away.y) && (0.0..reach).contains(&(side * away.z)))
}

pub fn ahead(rays: &[Ray], across: u8) -> (bool, bool) {
    const WALL_IS_NEAR: f32 = 1.5;
    const DEEPEST_STEP: f32 = 8.0;
    let quarter = RAYS_AROUND / 4;
    let (level, down) = if across == LEFT { (quarter, 2 * quarter - 1) } else { (3 * quarter, 2 * quarter + 1) };
    (rays[down].distance > DEEPEST_STEP || rays[down].is_deadly, rays[level].distance < WALL_IS_NEAR)
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use sf_game::invented::files;
    use sf_physics::Form;
    use sf_physics::math::{Quat, Transform, Vec3, vec3};

    use super::{LEFT, RIGHT, is_before_a_beam};
    use crate::starts::Starts;
    use crate::view::{Solid, View, hip};

    #[test]
    fn a_beam_on_the_way_stops_a_runner_unless_it_is_off_moves_or_is_above_the_head() {
        let random = &mut fastrand::Rng::with_seed(3);
        let starts = Starts::new(&Arc::new(files()), &[(2, 1)], 1, random).expect("starts");
        let mut game = starts.choose(2, random).expect("a fight");
        let mut view = View::of(&mut game);
        let from = hip(&game, 0).0;
        let beam = |up: f32, speed: f32, is_on: bool| Solid {
            form: Form::Box { half: vec3(0.1, 2.0, 0.1) },
            place: Transform { position: from + vec3(0.0, up, 1.0), rotation: Quat::IDENTITY },
            velocity: Vec3 { z: speed, ..Vec3::ZERO },
            is_on,
            is_a_beam: true,
            was_at: None,
        };
        let mut stops = |danger: Solid, across: u8| {
            view.dangers = vec![danger];
            is_before_a_beam(&game, &view, 0, across)
        };
        assert!(stops(beam(0.0, 0.0, true), LEFT) && !stops(beam(0.0, 0.0, true), RIGHT));
        assert!(!stops(beam(0.0, 0.0, false), LEFT) && !stops(beam(0.0, 10.0, true), LEFT));
        assert!(!stops(beam(4.0, 0.0, true), LEFT));
    }
}

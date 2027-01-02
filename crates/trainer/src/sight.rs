use std::collections::VecDeque;

use sf_characters::{BulletState, Fighter, Limb, Source, Weapon};
use sf_game::{Game, MAX_PLAYERS, WeaponsSpawn};
use sf_physics::BodyId;
use sf_physics::math::Vec3;

use crate::actions::{Choice, HEADS};
use crate::aim::{holds_a_gun, living_enemies};
use crate::outcome::fighter_in;
use crate::paths::Way;
use crate::routes::Ways;
use crate::rules::Rules;
use crate::view::{LONGEST_RAY, RAYS, View, hip, weapons_to_take};

pub const WEAPONS: usize = 80;
const LIMBS: usize = 14;
const BULLETS: usize = 8;
const LOOSE_WEAPONS: usize = 4;
const DANGERS: usize = 4;
const THINGS: usize = 6;
const DECISIONS_AGO: [usize; 4] = [2, 5, 10, 20];
const OWN_CHOICES: usize = 4;
const OF_A_WEAPON: usize = WEAPONS + 8;
const OF_A_BODY: usize = 1 + 2 + 2 * LIMBS + 4 + 2 + 15 + 1 + OF_A_WEAPON + 1 + 1 + 2;
const OF_A_WAY: usize = 5;
const OF_AN_ENEMY: usize = 1 + 2 + 1 + 1 + OF_A_BODY;
const OF_A_BULLET: usize = 1 + 2 + 2 + 1 + OF_A_WEAPON;
const OF_A_LOOSE_WEAPON: usize = 1 + 2 + 2 + OF_A_WEAPON;
const OF_A_DANGER: usize = 1 + 2 + 1 + 2;
const OF_A_THING: usize = 1 + 2 + 2 + 1 + 5;
const OF_A_RAY: usize = 3;
const OF_A_MEMORY: usize = 7;
const OF_A_CHOICE: usize = 6;
const OF_THE_RULES: usize = 1 + 1 + 1 + 4 + 1 + 3 + 1 + 1 + 1;
const OF_THE_PLACE: usize = 3;
pub const FEATURES: usize = OF_THE_RULES
    + OF_THE_PLACE
    + OF_A_BODY
    + RAYS * OF_A_RAY
    + 2 * OF_A_WAY
    + 1
    + (MAX_PLAYERS - 1) * OF_AN_ENEMY
    + BULLETS * OF_A_BULLET
    + LOOSE_WEAPONS * OF_A_LOOSE_WEAPON
    + DANGERS * OF_A_DANGER
    + THINGS * OF_A_THING
    + 2 * DECISIONS_AGO.len() * OF_A_MEMORY
    + OWN_CHOICES * OF_A_CHOICE;

const FORWARD: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };
const HEALTH: f32 = 100.0;
const SPEED: f32 = 20.0;
const BULLET_SPEED: f32 = 100.0;
const MAP: f32 = 15.0;
const NEAR: f32 = 5.0;
const LONGEST_SECONDS: f32 = 2.0;
const DELAY_FRAMES: f32 = 12.0;

#[derive(Clone, Copy, Debug)]
struct Moment {
    at: Vec3,
    velocity: Vec3,
    health: f32,
    is_blocking: bool,
    since_punch: f32,
    holds: bool,
}

#[derive(Clone, Debug, Default)]
pub struct Memory {
    moments: VecDeque<[Option<Moment>; MAX_PLAYERS]>,
    choices: [VecDeque<Choice>; MAX_PLAYERS],
    own_wounds_ahead_of_hits: [i32; MAX_PLAYERS],
}

impl Memory {
    pub fn note(&mut self, game: &Game) {
        self.note_the_shots(game);
        self.moments.push_front(std::array::from_fn(|seat| {
            (seat < game.controller_handler.players.len()).then(|| {
                let ((at, velocity), fighter) = (hip(game, seat), fighter_in(game, seat));
                Moment {
                    at,
                    velocity,
                    health: fighter.health_handler.health,
                    is_blocking: fighter.block_handler.is_blocking,
                    since_punch: fighter.fighting.since_punch,
                    holds: fighter.held.is_some(),
                }
            })
        }));
        self.moments.truncate(DECISIONS_AGO[DECISIONS_AGO.len() - 1] + 1);
    }

    fn note_the_shots(&mut self, game: &Game) {
        let players = &game.controller_handler.players;
        let Some(before) = self.moments.front() else { return };
        for (seat, before) in before.iter().enumerate().take(players.len()) {
            let own = fighter_in(game, seat);
            let is_hurt = before.as_ref().is_some_and(|before| own.health_handler.health < before.health);
            let shooter = players.iter().position(|player| Some(player.fighter) == own.controller.damager);
            let Some(shooter) = shooter.filter(|shooter| is_hurt && holds_a_gun(game, *shooter)) else { continue };
            if shooter == seat {
                self.own_wounds_ahead_of_hits[seat] += 1;
            } else if own.held.is_none() {
                self.own_wounds_ahead_of_hits[shooter] -= 1;
            }
        }
    }

    pub fn shots_come_back_to(&self, seat: usize) -> bool {
        self.own_wounds_ahead_of_hits[seat] > 0
    }

    pub fn note_the_choices(&mut self, choices: &[Choice]) {
        for (own, choice) in self.choices.iter_mut().zip(choices) {
            own.push_front(*choice);
            own.truncate(OWN_CHOICES);
        }
    }

    pub fn guess(&mut self, seat: usize, choice: Choice) {
        if let Some(last) = self.choices[seat].front_mut() {
            *last = choice;
        }
    }

    pub fn last_choice(&self, seat: usize) -> Choice {
        self.choices[seat].front().copied().unwrap_or_default()
    }
}

struct Writer<'a> {
    out: &'a mut [f32],
    at: usize,
}

impl Writer<'_> {
    fn put(&mut self, value: f32) {
        self.out[self.at] = if value.is_finite() { value.clamp(-5.0, 5.0) } else { 0.0 };
        self.at += 1;
    }

    fn say(&mut self, is_so: bool) {
        self.put(f32::from(u8::from(is_so)));
    }

    fn put_place(&mut self, place: Vec3, scale: f32) {
        self.put(place.y / scale);
        self.put(place.z / scale);
    }

    fn put_seconds(&mut self, seconds: f32) {
        self.put(seconds.clamp(-LONGEST_SECONDS, LONGEST_SECONDS) / LONGEST_SECONDS);
    }

    fn put_one_of(&mut self, chosen: Option<usize>, count: usize) {
        if let Some(chosen) = chosen.filter(|chosen| *chosen < count) {
            self.out[self.at + chosen] = 1.0;
        }
        self.at += count;
    }

    fn put_weapon(&mut self, game: &Game, weapon: Option<usize>) {
        let after = self.at + OF_A_WEAPON;
        self.put_one_of(weapon, WEAPONS);
        if let Some(armament) = weapon.and_then(|weapon| game.brawl.anatomy.armory.get(weapon)) {
            let Weapon { is_gun, full_auto, cooldown, start_bullets, gradual_rotation_speed, .. } = &armament.settings;
            let flight = armament.shot.as_ref().and_then(|shot| shot.flights.first()).map(|flight| &flight.settings);
            self.say(*is_gun);
            self.say(*full_auto);
            self.put_seconds(*cooldown);
            self.put(*start_bullets as f32 / 30.0);
            self.say(*gradual_rotation_speed <= 10_000.0);
            self.put(flight.map_or(0.0, |flight| flight.forward.speed / BULLET_SPEED));
            self.put(flight.and_then(|flight| flight.gravity).map_or(0.0, |own| own.amount / SPEED));
            self.put(flight.map_or(0.0, |flight| flight.collision.damage / HEALTH));
        }
        self.at = after;
    }

    fn put_body(&mut self, game: &Game, fighter: &Fighter) {
        const BETWEEN_PUNCHES: f32 = 0.3;
        let after = self.at + OF_A_BODY;
        let bodies = &game.stage.scene.bodies;
        let body = |limb: Limb| &bodies[fighter.bodies[limb as usize]];
        let hip = body(Limb::Hip);
        let (at, velocity) = (hip.center_to_world.position, hip.velocity);
        self.put(fighter.health_handler.health / HEALTH);
        self.put_place(velocity, SPEED);
        for limb in Limb::ALL {
            self.put_place(body(limb).center_to_world.position - at, 1.0);
        }
        for hand in [Limb::LeftHand, Limb::RightHand] {
            self.put_place(body(hand).velocity - velocity, SPEED);
        }
        self.put_place(fighter.aim.forward, 1.0);
        let (info, block, fighting) = (&fighter.info, &fighter.block_handler, &fighter.fighting);
        let held = fighter.held.as_ref();
        let settings = held.map(|held| &game.brawl.anatomy.armory[held.weapon].settings);
        self.say(info.is_grounded);
        self.say(info.is_being_grabbed);
        self.say(fighter.grab_handler.is_grabbing);
        self.say(block.is_blocking);
        self.say(fighter.controller.can_fly);
        self.say(fighting.counter > settings.map_or(BETWEEN_PUNCHES, |settings| settings.cooldown));
        self.put(block.block_force);
        for seconds in [
            info.since_grounded,
            info.since_fallen,
            info.since_wall,
            info.since_jumped,
            block.since_block_start,
            fighting.counter,
            fighting.since_punch,
            fighter.health_handler.since_damage,
        ] {
            self.put_seconds(seconds);
        }
        self.say(held.is_some());
        self.put_weapon(game, held.map(|held| held.weapon));
        let bullets = held.map_or(0.0, |held| held.bullets_left() as f32);
        self.put(bullets / 30.0);
        self.put(bullets / settings.map_or(1.0, |settings| settings.start_bullets.max(1) as f32));
        let barrel = held.map_or(Vec3::ZERO, |held| bodies[held.body()].pose().rotation.rotate(FORWARD));
        self.put_place(barrel, 1.0);
        debug_assert_eq!(self.at, after);
    }

    fn put_a_way(&mut self, way: Option<Way>) {
        const LONG: f32 = 30.0;
        let after = self.at + OF_A_WAY;
        if let Some(Way { length, toward: [up, along], .. }) = way {
            self.say(true);
            self.put(length / LONG);
            self.put(1.0 - (length / NEAR).min(1.0));
            self.put(up);
            self.put(along);
        }
        self.at = after;
    }

    fn put_the_rules(&mut self, game: &Game, seat: usize, rules: &Rules) {
        const SPAWNS: [WeaponsSpawn; 4] =
            [WeaponsSpawn::NORMAL, WeaponsSpawn::OFTEN, WeaponsSpawn::SELDOM, WeaponsSpawn::NEVER];
        const MINUTE: f32 = 60.0;
        self.put(rules.health as f32 / 300.0);
        self.say(rules.health == 1);
        self.say(rules.regenerates);
        self.put_one_of(SPAWNS.iter().position(|spawn| *spawn == rules.weapons_spawn), SPAWNS.len());
        self.say(rules.picks_up_with_full_hands);
        self.put_one_of(game.controller_handler.players.len().checked_sub(2), MAX_PLAYERS - 1);
        self.put(rules.share_of_weapons());
        self.put(rules.delays[seat] as f32 / DELAY_FRAMES);
        self.put(game.manager.match_time / MINUTE);
    }

    fn put_bullets(&mut self, game: &Game, seat: usize, from: Vec3) {
        let own = game.controller_handler.players[seat].fighter;
        let of_volleys = game.brawl.volleys.iter().flat_map(|volley| {
            let flying = volley.bullets.iter().filter(|bullet| bullet.state != BulletState::Gone);
            flying.map(move |bullet| (volley.shooter == Some(own), bullet, volley.source))
        });
        let mut found: Vec<_> =
            of_volleys.map(|(is_own, bullet, source)| (is_own, bullet.at - from, bullet, source)).collect();
        found.sort_by(|one, other| {
            one.0.cmp(&other.0).then(one.1.magnitude_squared().total_cmp(&other.1.magnitude_squared()))
        });
        let begin = self.at;
        for (place, (is_own, away, bullet, source)) in found.into_iter().take(BULLETS).enumerate() {
            self.at = begin + place * OF_A_BULLET;
            self.say(true);
            self.put_place(away, MAP);
            self.put_place(bullet.velocity(), BULLET_SPEED);
            self.say(is_own);
            let weapon = if let Source::Shot(weapon) = source { Some(weapon) } else { None };
            self.put_weapon(game, weapon);
        }
        self.at = begin + BULLETS * OF_A_BULLET;
    }

    fn put_loose_weapons(&mut self, game: &Game, from: Vec3) {
        let bodies = &game.stage.scene.bodies;
        let away = |body: BodyId| bodies[body].center_to_world.position - from;
        let mut found = weapons_to_take(game);
        found.sort_by(|one, other| away(one.0).magnitude_squared().total_cmp(&away(other.0).magnitude_squared()));
        let begin = self.at;
        for (place, (body, weapon)) in found.into_iter().take(LOOSE_WEAPONS).enumerate() {
            self.at = begin + place * OF_A_LOOSE_WEAPON;
            self.say(true);
            self.put_place(away(body), MAP);
            self.put_place(bodies[body].velocity, SPEED);
            self.put_weapon(game, (!game.manager.presents.contains(&body)).then_some(weapon));
        }
        self.at = begin + LOOSE_WEAPONS * OF_A_LOOSE_WEAPON;
    }

    fn put_the_surroundings(&mut self, game: &Game, view: &View, seat: usize, from: Vec3) {
        let begin = self.at;
        for (place, (away, danger)) in view.dangers_near(from).into_iter().take(DANGERS).enumerate() {
            self.at = begin + place * OF_A_DANGER;
            self.put(if danger.is_on { 1.0 } else { 0.5 });
            self.put_place(away, MAP);
            self.put(1.0 - (away.y.hypot(away.z) / NEAR).min(1.0));
            self.put_place(danger.velocity_at(from + away), SPEED);
        }
        let begin = begin + DANGERS * OF_A_DANGER;
        let mut things: Vec<_> = view.things.iter().map(|thing| (thing.at - from, thing)).collect();
        things.sort_by(|(one, a), (other, b)| {
            let distance = |away: &Vec3, reach: f32| away.y.hypot(away.z) - reach;
            b.is_snake.cmp(&a.is_snake).then(distance(one, a.reach).total_cmp(&distance(other, b.reach)))
        });
        for (place, (away, thing)) in things.into_iter().take(THINGS).enumerate() {
            self.at = begin + place * OF_A_THING;
            self.say(true);
            self.put_place(away, MAP);
            self.put_place(thing.velocity, SPEED);
            self.put(thing.reach / NEAR);
            self.say(thing.is_moved_by_others);
            self.say(thing.is_from_a_weapon);
            self.say(thing.is_snake);
            self.say(thing.by == Some(seat));
            self.say(thing.by.is_some_and(|by| by != seat && by < game.controller_handler.players.len()));
        }
        self.at = begin + THINGS * OF_A_THING;
    }

    fn put_memory(&mut self, memory: &Memory, seat: usize, enemy: Option<usize>, from: Vec3) {
        for who in [Some(seat), enemy] {
            for ago in DECISIONS_AGO {
                let after = self.at + OF_A_MEMORY;
                if let Some(then) = memory.moments.get(ago).zip(who).and_then(|(moments, who)| moments[who]) {
                    self.put_place(then.at - from, MAP);
                    self.put_place(then.velocity, SPEED);
                    self.say(then.is_blocking);
                    self.put_seconds(then.since_punch);
                    self.say(then.holds);
                }
                self.at = after;
            }
        }
        for ago in 0..OWN_CHOICES {
            let after = self.at + OF_A_CHOICE;
            if let Some(Choice(parts)) = memory.choices[seat].get(ago) {
                for (part, size) in parts.iter().zip(HEADS).take(OF_A_CHOICE) {
                    self.put(f32::from(*part) / (size - 1) as f32);
                }
            }
            self.at = after;
        }
    }
}

pub fn check(game: &Game) -> Result<(), String> {
    let weapons = game.brawl.anatomy.armory.len();
    if weapons > WEAPONS {
        return Err(format!("the game has {weapons} weapons, a bot can tell only {WEAPONS} apart"));
    }
    Ok(())
}

pub fn write(game: &Game, (view, ways): (&View, &Ways), memory: &Memory, rules: &Rules, seat: usize, out: &mut [f32]) {
    assert_eq!(out.len(), FEATURES);
    out.fill(0.0);
    let mut writer = Writer { out, at: 0 };
    let from = hip(game, seat).0;
    writer.put_the_rules(game, seat, rules);
    writer.put_place(from, MAP);
    writer.put(game.manager.last_applied_scale);
    writer.put_body(game, fighter_in(game, seat));
    for ray in &view.rays[seat] {
        writer.put(1.0 - (ray.distance / NEAR).min(1.0));
        writer.put(1.0 - ray.distance / LONGEST_RAY);
        writer.say(ray.is_deadly);
    }
    writer.put_a_way(ways.to_the_enemy);
    writer.put_a_way(ways.to_a_weapon.or(ways.to_the_next_drop));
    writer.say(ways.is_unsafe);
    let enemies = living_enemies(game, seat);
    let begin = writer.at;
    for (place, enemy) in enemies.iter().enumerate() {
        writer.at = begin + place * OF_AN_ENEMY;
        let away = hip(game, *enemy).0 - from;
        writer.say(true);
        writer.put_place(away, MAP);
        writer.put(1.0 - (away.y.hypot(away.z) / NEAR).min(1.0));
        writer.say(view.is_clear[seat][*enemy] || view.has_a_line_of_fire[seat][*enemy]);
        writer.put_body(game, fighter_in(game, *enemy));
    }
    writer.at = begin + (MAX_PLAYERS - 1) * OF_AN_ENEMY;
    writer.put_bullets(game, seat, from);
    writer.put_loose_weapons(game, from);
    writer.put_the_surroundings(game, view, seat, from);
    writer.put_memory(memory, seat, enemies.first().copied(), from);
    assert_eq!(writer.at, FEATURES);
}

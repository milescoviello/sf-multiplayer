use std::sync::Arc;

use sf_maps::{Part, Tree, draw};
use sf_physics::BodyId;
use sf_physics::casts::Hit;
use sf_physics::math::{Quat, Vec3, vec3};
use sf_physics::unity::from_euler_degrees;
use sf_stage::{Happening, Level, Luck, Stage};

use crate::answers::{Answers, compare, list, yes};
use crate::dice::Dice;
use crate::fighters_hurt_each_other::{LIMBS, Round, bits, tell_what_happened, words};
use crate::fights_over_the_network::spread;
use crate::projectile_collision::ProjectileCollision;
use crate::puppet::{GUN, cube, heavy_piece};
use crate::ray_cast_forward::RaycastHit;
use crate::shots::{Bullet, BulletState, BurstKind, Flight, Holder, Volley};
use crate::spawn_object::SpawnObject;
use crate::steam_stats_and_achievements::STAT_SNIPERKILLS_KEY;
use crate::weapons_that_lie::{bring_the_fighters, rush, tell_of_the_blow, thrust};
use crate::{Brawl, Event, Limb, MAP};

const SECONDS: f32 = 1.0 / 64.0;
const BOX: u64 = 7;
const NORMALS: [Vec3; 5] =
    [vec3(0.0, 1.0, 0.0), vec3(0.0, -1.0, 0.0), vec3(0.0, 0.0, 1.0), vec3(0.0, 0.0, -1.0), vec3(0.0, 0.6, 0.8)];

fn limb_of(part: usize) -> Limb {
    LIMBS.get(part).copied().unwrap_or(Limb::Head)
}

fn give_a_skull(brawl: &mut Brawl, stage: &mut Stage, dice: &mut Dice) {
    for own in &mut brawl.fighters {
        let part = &mut own.body_parts[Limb::Head as usize];
        part.multiplier = (1 + dice.roll(8)) as f32 / 3.0;
        part.start(&own.health_handler);
        part.on_enable();
        own.block_handler.is_blocking = dice.chance();
        own.block_handler.block_force = dice.roll(9) as f32 / 2.0;
        own.block_handler.block_angle = vec3(0.0, rush(dice), rush(dice));
        own.block_handler.since_block_start = dice.of(&[0.1, 0.1, 0.4]);
        let head = &mut stage.scene.bodies[own.body(Limb::Head)];
        (head.mass, head.inverse_mass) = (1.0, 1.0);
    }
}

fn change(flight: &mut Flight, dice: &mut Dice) -> Option<usize> {
    let settings = &mut flight.settings;
    settings.forward.speed = dice.of(&[80.0, 33.3]);
    settings.forward.mask = 255;
    settings.forward.dont_change_mask = true;
    let own = &mut settings.collision;
    own.force = dice.of(&[500.0, 21.7]);
    own.torso_force = dice.of(&[0.0, 0.0, 55.5]);
    own.damage = dice.of(&[5.0, 33.3, 90.0]);
    own.seconds_to_reach_full_damage = dice.of(&[0.0, 0.0, 0.07]);
    own.hard_damage_scale = dice.chance();
    own.never_stop = dice.one_in(4);
    own.stop_moving_when_hit_something = dice.one_in(10);
    own.give_local_damage_only = dice.one_in(5);
    own.freezes = dice.one_in(4);
    own.clips = 1 + dice.roll(3) as i32;
    own.clips2 = dice.roll(3) as i32;
    settings.gravity =
        dice.one_in(3).then(|| draw::Gravity { amount: 0.0, force: (f64::from(dice.roll(90)) / 7.0) as f32 });
    settings.bounce = dice
        .one_in(4)
        .then(|| draw::ProjectileBounce { bounces: dice.of(&[0, 1, 5]), lose_team_on_bounce: dice.chance() });
    let damager = dice.roll(3) as usize;
    (damager < 2).then_some(damager)
}

fn piece(threshold: f32) -> Tree {
    let mut own = heavy_piece([0.0; 3]);
    own.nodes[0].parts.push(cube(0));
    for part in &mut own.nodes[0].parts {
        if let Part::Destructible(destructible) = part {
            (destructible.simple, destructible.threshold) = (true, threshold);
        }
    }
    own
}

fn thing() -> Tree {
    let mut own = piece(1.0);
    own.nodes[0].parts.retain(|part| !matches!(part, Part::Destructible(_)));
    own
}

struct Range {
    stage: Stage,
    brawl: Brawl,
    round: Round,
    volley: Volley,
    flight: Flight,
    bullet: Bullet,
    met: [BodyId; 2],
}

impl Range {
    fn begin(dice: &mut Dice) -> Self {
        let (mut stage, mut brawl, round) = bring_the_fighters(dice);
        give_a_skull(&mut brawl, &mut stage, dice);
        brawl.connected_players = vec![Some(0), Some(1)];
        let flight = &mut Arc::make_mut(&mut brawl.anatomy.armory)[GUN].shot.as_mut().expect("a shot").flights[0];
        flight.is_a_snipers = dice.one_in(4);
        let shooter = change(flight, dice);
        let flight = flight.clone();
        let random = stage.random.clone();
        brawl.fire(&mut stage, 0, GUN, Vec3::ZERO, vec3(0.0, 0.0, 1.0));
        stage.random = random;
        let mut volley = brawl.volleys.pop().expect("a volley");
        volley.shooter = shooter;
        let bullet = volley.bullets.remove(0);
        let met = [(BOX, thing()), (MAP, piece(if round.is_online { 1.0 } else { f32::MAX }))].map(|(id, tree)| {
            let level = Level::new(&mut stage, &tree, Luck::of(|_, [least, _]| least));
            let body = level.bodies().next().expect("a body");
            brawl.levels.insert(id, level);
            body
        });
        Self { stage, brawl, round, volley, flight, bullet, met }
    }

    fn holder(&self) -> Holder {
        Holder::new(&self.flight, &self.volley.root)
    }

    fn weigh(&mut self, body: BodyId, mass: f32, is_kinematic: bool) {
        for own in &mut self.stage.scene.bodies {
            (own.kick, own.push) = (Vec3::ZERO, Vec3::ZERO);
            (own.mass, own.inverse_mass) = (mass, 1.0 / mass);
        }
        self.stage.scene.bodies[body].is_kinematic = is_kinematic;
    }

    fn hit(&mut self, dice: &mut Dice, told: &mut Answers) {
        self.bullet.collision.update(SECONDS);
        let place = spread(dice);
        let holder = self.holder();
        self.bullet.turn_to(from_euler_degrees([dice.roll(360) as f32, 0.0, 0.0]), &holder);
        self.bullet.stand_at(place, &holder);
        let struck = dice.roll(11) as usize;
        let who = dice.roll(2) as usize;
        let met = match struck {
            0..=7 => Some(self.brawl.fighters[who].body(limb_of(struck % 4))),
            8 | 9 => Some(self.met[struck - 8]),
            _ => None,
        };
        let mass = dice.of(&[1.0, 2.0, 8.0, 64.0, 128.0]);
        let is_kinematic = struck >= 8 && dice.one_in(3);
        let point = spread(dice);
        let normal = dice.of(&NORMALS);
        let any = self.met[0];
        self.weigh(met.unwrap_or(any), mass, is_kinematic && met.is_some());
        let shape = met.map(|met| self.stage.scene.shapes_of(met)[0]);
        let hit = RaycastHit { shape, at: Hit { distance: 0.0, point, normal } };
        let Self { stage, brawl, volley, bullet, flight, .. } = self;
        let turns_back = ProjectileCollision::hit_object(brawl, stage, volley, bullet, flight, &hit);
        self.stage.scene.bodies[any].is_kinematic = false;
        self.tell(turns_back, (met, who), told);
    }

    fn tell(&mut self, turns_back: bool, (met, who): (Option<BodyId>, usize), told: &mut Answers) {
        self.tell_of_the_dents(told);
        let mut has_won = false;
        for index in [who, 1 - who] {
            let events = &mut self.brawl.fighters[index].events;
            has_won |= events.contains(&Event::WonWithRicochet);
            tell_what_happened(&mut self.brawl, index, &mut self.round, told);
        }
        for burst in std::mem::take(&mut self.brawl.bursts) {
            if let Some(force) = burst.force_added.filter(|_| self.round.is_online) {
                told.say(format_args!("adds a force 9 {} Impulse", words(force)));
            }
            let volume = bits(if self.bullet.collision.is_young() { 0.2 } else { 1.0 });
            for clip in burst.heard.into_iter().flatten().filter(|_| burst.kind != BurstKind::Neither) {
                told.say(format_args!("plays clip{clip} {volume}"));
            }
        }
        let Quat { x, y, z, w } = self.bullet.turn;
        let turn = list([x, y, z, w].map(|part| f64::from(part).mul_add(4096.0, 0.5).floor()));
        let bounces = self.bullet.bounce.map_or("flies".into(), |own| format!("bounces {}", own.bounces));
        let (mask, flies) = (self.bullet.forward.mask.cast_signed(), self.bullet.state == BulletState::Flies);
        let flags = [flies, self.bullet.collision.is_done()].map(yes).join(" ");
        let place = words(self.bullet.at);
        told.say(format_args!("{} {place} {turn} {mask} {flags} {bounces}", yes(turns_back)));
        let shoved = met.map_or("nothing".into(), |met| thrust(&self.stage, met));
        let unlocked = self.brawl.steam_stats.achievements.iter().filter(|(_, own)| own.is_achieved);
        let unlocked = list(unlocked.map(|(achievement, _)| achievement.name()));
        let kills = self.brawl.steam_stats.stat(STAT_SNIPERKILLS_KEY);
        let drags = self.brawl.fighters.iter_mut().flat_map(|own| &mut own.rigidbody_settings.drag_handlers);
        let frozen =
            drags.filter_map(|own| (own.extra_drag > 0.0).then(|| std::mem::take(&mut own.extra_drag))).count();
        told.say(format_args!("{shoved} {} {kills} {frozen} {unlocked}", yes(has_won)));
        for index in 0..2 {
            tell_of_the_blow(&self.brawl, &self.stage, index, told);
            let own = &self.brawl.fighters[index];
            let head = thrust(&self.stage, own.body(Limb::Head));
            told.say(format_args!("{head} {} {}", own.stats.bullets_hit, own.stats.bullets_missed));
        }
    }

    fn tell_of_the_dents(&mut self, told: &mut Answers) {
        for level in self.brawl.levels.values_mut() {
            for happened in std::mem::take(&mut level.happened) {
                if let Happening::Break { force, multiplier, .. } = happened {
                    let damager = self.volley.shooter.map_or(-1, |damager| damager as i32);
                    told.say(format_args!("dents {} {} {damager}", words(force), bits(multiplier)));
                }
            }
        }
    }
}

fn told_of(volley: &Volley) -> String {
    let Quat { x, y, z, w } = volley.root.rotation;
    let turn = list([x, y, z, w].map(|part| f64::from(part).mul_add(4096.0, 0.5).floor()));
    let masks = list(volley.bullets.iter().map(|bullet| bullet.forward.mask.cast_signed()));
    format!("makes {} {turn} {masks}", words(volley.root.position))
}

#[test]
fn what_a_shot_leaves_behind_spares_who_fired_it() {
    compare("SpawnObject", |dice, told| {
        let (mut stage, mut brawl, _) = bring_the_fighters(dice);
        let mut leaves = brawl.anatomy.armory[GUN].shot.clone().expect("a shot");
        leaves.flights = dice.some(1, 3, |dice, _| {
            let mut flight = leaves.flights[0].clone();
            flight.settings.forward.mask = dice.of(&[u32::MAX, 255]);
            flight.settings.forward.dont_change_mask = dice.one_in(3);
            flight
        });
        leaves.turns = (0..leaves.flights.len()).collect();
        brawl.anatomy.bursts = Arc::new(vec![leaves]);
        let own = SpawnObject {
            obj: 0,
            can_only_be_called_once: dice.chance(),
            identity_rotation: dice.chance(),
            mirror_layers: dice.chance(),
        };
        let damager = dice.roll(2) as usize;
        brawl.fire(&mut stage, damager, GUN, Vec3::ZERO, vec3(0.0, 0.0, 1.0));
        let mut volley = brawl.volleys.pop().expect("a volley");
        for _ in 0..3 {
            let bullet = &mut volley.bullets[0];
            bullet.at = spread(dice);
            bullet.turn = from_euler_degrees([dice.roll(360) as f32, 0.0, 0.0]);
            own.go(&mut brawl, &mut stage, bullet, volley.shooter);
            let made = std::mem::take(&mut brawl.volleys);
            for volley in &made {
                told.say(told_of(volley));
            }
            told.say(made.len());
        }
    });
}

#[test]
fn a_bullet_hits_as_in_the_game() {
    compare("ProjectileCollision", |dice, told| {
        let mut own = Range::begin(dice);
        for _ in 0..3 {
            own.hit(dice, told);
        }
    });
}

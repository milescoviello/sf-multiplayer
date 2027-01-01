use sf_maps::UnityRandom;
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_stage::{Level, Luck, Stage};

use crate::anatomy::Limb;
use crate::answers::{Answers, compare, list, yes};
use crate::black_hole::BlackHole;
use crate::block_handler::BlockHandler;
use crate::body_part::{BodyPart, Wound};
use crate::dice::Dice;
use crate::fighter::{Brawl, Event, Fighter};
use crate::fighting::Fighting;
use crate::health_handler::{Damage, DamageType, HealthHandler, HealthOptions};
use crate::memory_bucket::BlockData;
use crate::puppet::{SWORD, heavy_piece, two_players};
use crate::{AI, EMemoryBucketType, EResult, MAP, OneShot};

const FLESH_AND_GUN: [Limb; 2] = [Limb::LeftArm, Limb::RightArm];
pub(crate) const LIMBS: [Limb; 3] = [Limb::LeftArm, Limb::RightArm, Limb::Torso];

pub(crate) fn bits(value: f32) -> String {
    format!("{:08x}", value.to_bits())
}

pub(crate) fn words(value: Vec3) -> String {
    [value.x, value.y, value.z].map(bits).join(",")
}

pub(crate) fn way(dice: &mut Dice) -> Vec3 {
    let y = (dice.roll(9) as f32 - 4.0) / 4.0;
    vec3(0.0, y, (dice.roll(9) as f32 - 4.0) / 4.0)
}

fn some_damage(dice: &mut Dice) -> f32 {
    if dice.one_in(6) { 666.666 } else { dice.roll(400) as f32 / 7.0 }
}

fn choose(brawl: &mut Brawl, dice: &mut Dice) {
    let hp = dice.of(&[100.0, 200.0, 300.0, 25.0]);
    brawl.health_options = HealthOptions { hp, regenerates: dice.roll(2) == 1 };
    brawl.is_fight_on = !dice.one_in(6);
    brawl.is_in_the_menu = dice.one_in(6);
}

fn name(dmg_type: DamageType) -> &'static str {
    match dmg_type {
        DamageType::Punch => "Punch",
        DamageType::LocalDamage => "LocalDamage",
        DamageType::Other => "Other",
    }
}

#[derive(Default)]
pub(crate) struct Round {
    pub(crate) is_online: bool,
    characters_alive: Vec<usize>,
    removed: [usize; 2],
}

fn tell_the_event(index: usize, event: &Event, round: &mut Round, told: &mut Answers) {
    match event {
        Event::UnitWasDamaged { damage, killing_blow, dmg_type, particles_toward } => {
            let blood = particles_toward.map_or_else(|| "no blood".into(), words);
            let (damage, killing_blow, dmg_type) = (bits(*damage), yes(*killing_blow), name(*dmg_type));
            told.say(format_args!("tells of {index} {damage} {killing_blow} {dmg_type} {blood}"));
        }
        Event::PlayedOneShot(OneShot { chosen, volume, .. }) => {
            told.say(format_args!("plays clip{chosen} {}", bits(*volume)));
        }
        Event::Died => told.say(format_args!("dies {index}")),
        Event::LeftATrail => told.say(format_args!("leaves a trail {index}")),
        Event::ExitedPlayMode => told.say("leaves the play mode"),
        Event::LeftTheHoard => {
            round.characters_alive.retain(|alive| *alive != index);
            round.removed[index] += 1;
        }
        Event::Pushed { fighter, limb, force, kind, .. } => {
            if round.is_online {
                let limb = LIMBS.iter().position(|own| own == limb).unwrap_or(LIMBS.len());
                told.say(format_args!("tells of a push {fighter} {limb} {} {kind:?}", words(*force)));
            }
        }
        Event::Burned { force } => {
            if round.is_online {
                told.say(format_args!("tells of a push {index} {} VelocityChange", words(*force)));
            }
            told.say(format_args!("pushes {} 2", words(*force).replace(',', " ")));
        }
        Event::Bled { at, speed, drops, .. } => {
            told.say(format_args!("flies at {}", bits(*speed)));
            told.say(format_args!("bleeds {drops} {}", words(*at)));
        }
        _ => {}
    }
}

pub(crate) fn tell_what_happened(brawl: &mut Brawl, index: usize, round: &mut Round, told: &mut Answers) {
    for event in std::mem::take(&mut brawl.fighters[index].events) {
        tell_the_event(index, &event, round, told);
    }
}

fn make_a_computer_player(brawl: &mut Brawl, index: usize, round: &mut Round, dice: &mut Dice) {
    let own = &mut brawl.fighters[index];
    own.health_handler.can_be_killed_without_ownership = dice.one_in(6);
    if dice.one_in(4) {
        own.controller.is_ai = true;
        own.ai = Some(AI { reaction_hit_reset: dice.of(&[0.0, -0.5, -0.25]), ..AI::default() });
        round.characters_alive.push(index);
    }
}

fn arm(brawl: &mut Brawl, stage: &mut Stage, index: usize) {
    if brawl.fighters[index].held.is_none() {
        let random = stage.random.clone();
        Fighting::pick_up_weapon(&mut brawl.fighters[index], &brawl.anatomy, stage, SWORD, 0.02);
        brawl.note_the_weapons();
        brawl.fighters[index].events.clear();
        stage.random = random;
    }
}

fn pass(
    brawl: &mut Brawl,
    stage: &mut Stage,
    (index, round): (usize, &mut Round),
    dice: &mut Dice,
    told: &mut Answers,
) {
    let seconds = (1 + dice.roll(8)) as f32 / 60.0;
    let skips = if dice.one_in(8) { 1.5 } else { 0.0 };
    let height = if dice.one_in(12) { -250.0 } else { 1.0 };
    let head = brawl.fighters[index].body(Limb::Head);
    let rotation = stage.scene.place_of_the_object(head).rotation;
    stage.scene.place(head, &Transform { position: vec3(0.0, height, 0.0), rotation });
    brawl.time_since_level_load = brawl.time_since_level_load + seconds + skips;
    brawl.clock = f64::from(brawl.time_since_level_load);
    for index in 0..2 {
        let statics = brawl.statics(stage.side);
        HealthHandler::update(&mut brawl.fighters[index], &brawl.anatomy, stage, &statics, seconds);
        brawl.fighters[index].health_handler.coroutines.begin_a_frame(skips);
        tell_what_happened(brawl, index, round, told);
    }
    for index in 0..2 {
        HealthHandler::wait_then_exit_play_mode(&mut brawl.fighters[index]);
        tell_what_happened(brawl, index, round, told);
    }
}

fn crush(brawl: &mut Brawl, stage: &mut Stage, (index, limb): (usize, Limb), damager: Option<usize>, dice: &mut Dice) {
    let mass = dice.of(&[650.0, 750.0, 800.0]);
    let is_kinematic = dice.one_in(6);
    let at = |y: f32| Transform { position: vec3(0.0, y, 0.0), rotation: Quat::IDENTITY };
    let level = brawl.levels.get_mut(&MAP).expect("a map");
    level.write(stage, 0, at(dice.roll(9) as f32 / 7.0));
    let piece = level.bodies().next().expect("a piece");
    let heights = FLESH_AND_GUN.map(|_| at(dice.roll(5) as f32 / 7.0));
    let own = &brawl.fighters[index];
    let head = own.body(Limb::Head);
    let place_of_the_head = stage.scene.place_of_the_object(head);
    own.bodies.iter().for_each(|body| stage.scene.place(*body, &heights[0]));
    stage.scene.place(own.body(FLESH_AND_GUN[1]), &heights[1]);
    let body = own.body(limb);
    let it = &mut stage.scene.bodies[piece];
    (it.mass, it.inverse_mass, it.is_kinematic) = (mass, 1.0 / mass, is_kinematic);
    brawl.note_who_struck(piece, damager);
    BodyPart::on_collision_stay(brawl, stage, body, piece);
    stage.scene.place(head, &place_of_the_head);
}

fn pass_a_killing_floor(brawl: &mut Brawl, stage: &mut Stage, round: &mut Round, dice: &mut Dice, told: &mut Answers) {
    let at = |position| Transform { position, rotation: Quat::IDENTITY };
    for own in &brawl.fighters {
        stage.scene.place(own.body(Limb::Torso), &at(way(dice)));
    }
    brawl.levels.get_mut(&MAP).expect("a map").write(stage, 0, at(way(dice)));
    brawl.killing_floors = vec![0];
    brawl.pass_the_killing_floors(stage);
    let dies = |own: &Fighter| own.events.iter().any(|event| matches!(event, Event::Died));
    let the_list_changes = brawl.fighters.iter().any(dies);
    for index in 0..2 {
        tell_what_happened(brawl, index, round, told);
    }
    if the_list_changes {
        told.say("it fails");
    }
}

fn hurt(
    brawl: &mut Brawl,
    stage: &mut Stage,
    (index, what, round): (usize, u32, &mut Round),
    dice: &mut Dice,
    told: &mut Answers,
) {
    let other = dice.roll(2) as usize;
    let damager = (!dice.one_in(3)).then_some(other);
    let dmg_type = dice.of(&[DamageType::Punch, DamageType::LocalDamage, DamageType::Other]);
    let limb = FLESH_AND_GUN[dice.roll(2) as usize];
    let body = brawl.fighters[index].body(limb);
    let mut is_hurt = None;
    match what {
        0..=2 => pass(brawl, stage, (index, round), dice, told),
        3 | 4 => {
            let (damage, bleeds) = (some_damage(dice), dice.chance());
            way(dice);
            let toward = way(dice);
            let own = Damage { damage, damager, dmg_type, particles_toward: bleeds.then_some(toward) };
            is_hurt = Some(HealthHandler::take_damage(brawl, stage, index, own));
        }
        5 => HealthHandler::take_damage_from_network(brawl, stage, index, some_damage(dice), Some(other)),
        6 => HealthHandler::deal_lava_damage(brawl, stage, index, way(dice)),
        7 => HealthHandler::fall_out(&mut brawl.fighters[index], &mut stage.random),
        8 => {
            if dice.one_in(3) {
                HealthHandler::forced_die(&mut brawl.fighters[index], &brawl.anatomy, stage, brawl.clock);
            }
        }
        9 => choose(brawl, dice),
        10 => {
            let own = &mut brawl.fighters[index];
            own.info.is_dead = false;
            own.health_handler.health = 100.0;
            own.health_handler.since_spawn = dice.roll(3) as f32 / 2.0;
            own.health_handler.boss_health_z = dice.of(&[100.0, 100.0, 400.0]);
        }
        11 => arm(brawl, stage, index),
        12 => BodyPart::take_damage(brawl, stage, body, some_damage(dice), damager),
        13 | 14 => {
            let (damage, position, direction) = (some_damage(dice), way(dice), way(dice));
            let wound = Wound { damage, position, direction, damager };
            if what == 13 {
                BodyPart::take_damage_with_particle(brawl, stage, body, wound, dmg_type);
            } else {
                BodyPart::take_physical_damage_with_particle(brawl, stage, body, wound);
            }
        }
        15 => {
            let own = &mut brawl.fighters[index];
            let part = &mut own.body_parts[limb as usize];
            if dice.chance() { part.on_enable() } else { part.late_update(&own.health_handler) }
        }
        16 => {
            let info = &mut brawl.fighters[index].info;
            info.fall(dice.roll(40) as f32 / 7.0);
            told.say(bits(info.since_fallen));
        }
        17 => {
            let mass = dice.roll(700) as f32 / 0.9;
            let share = dice.some(3, 3, |dice, _| dice.roll(90) as f32 / 7.0);
            let velocity = vec3(share[0], share[1], share[2]);
            told.ask("KineticEnergy", Some(bits(BodyPart::kinetic_energy(mass, velocity))));
        }
        18 => BlockHandler::do_block(brawl, &mut stage.random, index),
        21 => pass_a_killing_floor(brawl, stage, round, dice, told),
        22 => {
            let alive: Vec<usize> = (0..2).filter(|index| !brawl.fighters[*index].info.is_dead).collect();
            BlackHole::on_match_ended(brawl, &alive);
        }
        _ => crush(brawl, stage, (index, limb), damager, dice),
    }
    tell_what_happened(brawl, index, round, told);
    if let Some(is_hurt) = is_hurt {
        told.say(yes(is_hurt));
    }
}

fn tell(brawl: &mut Brawl, index: usize, round: &Round, told: &mut Answers) {
    let now = brawl.clock;
    let own = &mut brawl.fighters[index];
    let memory = own.controller.get_memory_bucket(EMemoryBucketType::Transient);
    let taken = memory.copy::<f32>("DamageTaken").expect("a number").unwrap_or(0.0);
    let blocked = memory.copy::<BlockData>("BlockData").expect("a block").map_or(-1.0, |own| own.block_time_stamp);
    let health = &own.health_handler;
    let numbers = [health.health, health.max_health, health.since_damage, health.since_spawn].map(bits).join(" ");
    let damager = own.controller.damager.map_or(-1, |damager| damager as i32);
    let died = [health.first_death_flag, health.died_within_seconds(now, 1.5), own.held.is_some()].map(yes).join(" ");
    told.say(format_args!(
        "{numbers} {} {damager} {} {} {} {} {died} {} {}",
        yes(own.info.is_dead),
        bits(own.grab_handler.grab_strength),
        bits(own.fighting.counter),
        round.characters_alive.len(),
        round.removed[index],
        bits(taken),
        bits(blocked),
    ));
    let parts = FLESH_AND_GUN.map(|limb| own.body_parts[limb as usize]);
    let weakness = list(parts.map(|part| bits(part.weakness)));
    let gun_hp = list(parts.map(|part| bits(part.current_gun_hp)));
    let unlocked = brawl.steam_stats.achievements.iter().filter(|(_, own)| own.is_achieved);
    told.say(format_args!("{weakness} {gun_hp} {}", list(unlocked.map(|(achievement, _)| achievement.name()))));
}

pub(crate) fn begin(dice: &mut Dice) -> (Stage, Brawl, Round) {
    let random = UnityRandom::new(dice.roll(1_000_000) as i32);
    let is_online = dice.chance();
    let (mut stage, mut brawl) = two_players(is_online);
    (stage.random, brawl.clock) = (random, 0.0);
    brawl.is_play_testing = dice.one_in(5);
    brawl.steam_stats.steam.is_initialized = true;
    brawl.steam_stats.on_user_stats_received(EResult::Ok);
    let mut round = Round { is_online, ..Round::default() };
    for index in 0..2 {
        let own = &mut brawl.fighters[index];
        own.health_handler.death_clips = 4;
        own.block_handler.block_connect_clips = 3;
        own.grab_handler.grab_strength = 1.0;
        own.health_handler.fall_out_clips = dice.roll(5) as i32;
        own.health_handler.has_weakness = dice.chance();
        own.controller.has_control = index == 0 || dice.chance();
        make_a_computer_player(&mut brawl, index, &mut round, dice);
        let own = &mut brawl.fighters[index];
        for limb in FLESH_AND_GUN {
            let part = &mut own.body_parts[limb as usize];
            part.multiplier = (1 + dice.roll(8)) as f32 / 3.0;
            part.gun_hp = dice.roll(40) as f32 / 3.0;
            part.start(&own.health_handler);
            part.on_enable();
            part.is_gun = limb == FLESH_AND_GUN[1];
        }
    }
    choose(&mut brawl, dice);
    (stage, brawl, round)
}

fn fight(dice: &mut Dice, told: &mut Answers) {
    let (mut stage, mut brawl, mut round) = begin(dice);
    let level = Level::new(&mut stage, &heavy_piece([0.0; 3]), Luck::of(|_, [least, _]| least));
    brawl.levels.insert(MAP, level);
    for _ in 0..25 {
        let (index, what) = (dice.roll(2) as usize, dice.roll(23));
        told.say(format_args!("{what} {index}"));
        hurt(&mut brawl, &mut stage, (index, what, &mut round), dice, told);
        tell(&mut brawl, index, &round, told);
    }
}

#[test]
fn health_wounds_and_deaths_are_those_of_the_game() {
    compare("HealthHandler", fight);
}

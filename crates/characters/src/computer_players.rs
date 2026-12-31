use sf_maps::UnityRandom;
use sf_physics::math::{Vec3, vec3};
use sf_physics::unity::Object;

use crate::answers::{Answers, compare, list, yes};
use crate::dice::Dice;
use crate::{AI, Aim, Controller, Ground, HoardHandler, Leaves, RemoveAI, Surroundings, Target};

const FRAMES: [f32; 3] = [1.0 / 64.0, 1.0 / 60.0, 0.1];

fn bits(value: f32) -> String {
    format!("{:08x}", (value + 0.0).to_bits())
}

fn words(value: Vec3) -> String {
    [value.x, value.y, value.z].map(bits).join(",")
}

fn share(dice: &mut Dice, parts: f32) -> f32 {
    dice.roll(17) as f32 / parts
}

fn somewhere(dice: &mut Dice) -> Vec3 {
    let y = share(dice, 2.0) - 4.0;
    vec3(0.0, y, share(dice, 1.0) - 8.0)
}

fn begin(dice: &mut Dice) -> UnityRandom {
    UnityRandom::new(dice.roll(1_000_000) as i32)
}

#[derive(Default)]
struct Field {
    head: Vec3,
    players: Vec<(Vec3, bool)>,
    guns: Vec<Option<Vec3>>,
    is_swinging: bool,
    weapon: Option<bool>,
}

impl Surroundings for Field {
    fn head(&self) -> Vec3 {
        self.head
    }

    fn players(&self) -> Vec<usize> {
        (0..self.players.len()).collect()
    }

    fn is_dead(&self, player: usize) -> Option<bool> {
        self.players.get(player).map(|(_, is_dead)| *is_dead)
    }

    fn newest_gun(&self) -> Option<usize> {
        self.guns.iter().rposition(Option::is_some)
    }

    fn place_of(&self, target: Target) -> Option<Vec3> {
        match target {
            Target::Player(player) => self.players.get(player).map(|(place, _)| *place),
            Target::Gun(gun) => self.guns[gun],
        }
    }

    fn is_swinging(&self) -> bool {
        self.is_swinging
    }

    fn holds_a_gun(&self) -> Option<bool> {
        self.weapon
    }
}

impl Field {
    fn change(&mut self, dice: &mut Dice) {
        if dice.one_in(4) {
            self.head = somewhere(dice);
        }
        for (place, is_dead) in &mut self.players {
            if dice.one_in(4) {
                *place = somewhere(dice);
            }
            *is_dead ^= dice.one_in(20);
        }
        if dice.one_in(12) {
            match self.newest_gun() {
                Some(gun) => self.guns[gun] = None,
                None => self.guns.push(Some(if dice.one_in(4) { vec3(0.0, 12.0, 0.0) } else { somewhere(dice) })),
            }
        }
    }

    fn arm(&mut self, dice: &mut Dice) {
        self.is_swinging = dice.one_in(4);
        if dice.one_in(12) {
            self.weapon = if self.weapon.is_none() { Some(dice.chance()) } else { None };
        }
    }
}

fn one_of(dice: &mut Dice, choices: &[f32], parts: f32) -> f32 {
    let last = share(dice, parts);
    dice.of(&[choices, &[last]].concat())
}

fn mind(dice: &mut Dice) -> AI {
    AI {
        range: share(dice, 4.0),
        can_attack: !dice.one_in(5),
        height_range: if dice.chance() { f32::INFINITY } else { share(dice, 8.0) },
        preferred_range: one_of(dice, &[0.0], 8.0),
        jump_offset: share(dice, 8.0),
        targeting_smoothing: one_of(dice, &[0.0], 4.0),
        velocity_smoothness: one_of(dice, &[0.0, 2.0], 4.0),
        go_for_guns: dice.chance(),
        dont_aim_when_attacking: dice.chance(),
        start_attack_delay: one_of(dice, &[0.0], 16.0),
        ..AI::default()
    }
}

fn think(dice: &mut Dice, told: &mut Answers) {
    let mut random = begin(dice);
    let mut field = Field { players: dice.some(0, 3, |_, _| (Vec3::ZERO, false)), ..Field::default() };
    let force_multiplier = dice.roll(900) as f32 / 7.0;
    let mut own = mind(dice);
    let mut aim = Aim::looking_ahead(Object::world(), Vec3::ZERO, 1.0);
    let mut place = Vec3::ZERO;
    told.say(bits(AI::set_stats(force_multiplier, &mut random)));
    for _ in 0..40 {
        let seconds = dice.of(&FRAMES);
        field.change(dice);
        let has_a_behaviour = own.behaviour_target.is_some() != dice.one_in(12);
        if dice.one_in(8) {
            place = if dice.one_in(4) { Vec3::ZERO } else { somewhere(dice) };
        }
        own.behaviour_target = has_a_behaviour.then_some(place);
        field.arm(dice);
        let pace_state = dice.roll(3);
        let acts = own.update(&field, &mut aim, &mut random, seconds);
        acts.moves.iter().for_each(|velocity| told.say(format_args!("moves {}", bits(*velocity))));
        for (_, what) in [(acts.jumps, "jumps"), (acts.attacks, "attacks")].iter().filter(|(acts, _)| *acts) {
            told.say(what);
        }
        let pace_state = if acts.is_after_someone { 0 } else { pace_state };
        let numbers = [own.reaction_time, own.start_attack_delay, own.velocity, own.counter, own.reaction_counter];
        let target = own.target.filter(|target| field.place_of(*target).is_some());
        let target = target.map_or_else(
            || "nobody".into(),
            |target| match target {
                Target::Player(player) => format!("player {player}"),
                Target::Gun(_) => "gun".into(),
            },
        );
        let numbers = numbers.map(bits).join(" ");
        told.say(format_args!("{} {pace_state} {} {numbers} {target}", words(aim.forward), yes(own.attacking)));
    }
}

#[test]
fn a_computer_player_moves_aims_and_attacks_as_in_the_game() {
    compare("AI", think);
}

#[derive(Default)]
struct Spawned {
    controller: Controller,
    name: String,
    at: Vec3,
    mat: Option<u64>,
}

struct Arena<'a> {
    random: UnityRandom,
    spawned: Vec<Spawned>,
    told: &'a mut Answers,
}

impl Ground<String> for Arena<'_> {
    fn random(&mut self) -> &mut UnityRandom {
        &mut self.random
    }

    fn instantiate(&mut self, unit: &String, at: Vec3) -> usize {
        self.spawned.push(Spawned { name: format!("{unit}(Clone)"), at, ..Spawned::default() });
        self.spawned.len() - 1
    }

    fn controller(&mut self, character: usize) -> &mut Controller {
        &mut self.spawned[character].controller
    }

    fn set_collision(&mut self, _: usize, is_on: bool) {
        self.told.say(format_args!("collides with others {}", yes(is_on)));
    }

    fn wear(&mut self, character: usize, mat: u64) {
        self.spawned[character].mat = Some(mat);
    }
}

fn send_in(dice: &mut Dice, told: &mut Answers) {
    const PAINT: u64 = 7;
    let mut arena = Arena { random: begin(dice), spawned: vec![], told };
    let paint = [(); 3].map(|()| share(dice, 16.0));
    let mut own = HoardHandler::new("character".to_owned(), PAINT);
    own.waves = dice.one_in(3);
    own.wave_units = dice.roll(4) as usize;
    own.spawn = somewhere(dice);
    own.random_spawn = Vec3::from_array([8.0, 8.0, 2.0].map(|parts| share(dice, parts)));
    own.unit_waves = dice.some(1, 3, |dice, wave| dice.some(1, 3, |_, at| format!("unit {wave}{at}")));
    let can_spawn_bots = !dice.one_in(3);
    own.start(&mut arena);
    for _ in 0..30 {
        own.begin_a_frame(dice.of(&FRAMES));
        own.specific_number = dice.roll(4) as usize;
        if dice.one_in(12) && own.spawn(&mut arena).is_none() {
            arena.told.say("sends a wave fails");
        }
        if !own.characters_alive().is_empty() && dice.one_in(5) {
            own.remove_ai(dice.of(own.characters_alive()));
        }
        own.update(can_spawn_bots, &mut arena);
        own.go_on_after_the_updates(&mut arena);
        let [alive, wave] = [own.characters_alive().len(), own.current_wave()];
        arena.told.say(format_args!("{alive} {wave} {}", own.how_many_waves_come()));
        if let Some(last) = own.characters_alive().last() {
            let Spawned { controller, name, at, mat } = &arena.spawned[*last];
            let player_id = if controller.is_ai { "-1" } else { "0" };
            let worn = if *mat == Some(PAINT) { format!("paint paint {}", bits(paint[2])) } else { "nothing".into() };
            arena.told.say(format_args!("{name} {} {} {player_id} {worn}", words(*at), yes(controller.is_ai)));
        }
    }
}

#[test]
fn the_hoard_sends_in_the_waves_of_the_game() {
    compare("HoardHandler", send_in);
}

#[test]
fn a_dead_computer_player_leaves_after_four_seconds() {
    compare("RemoveAI", |dice, told| {
        begin(dice);
        let mut limbs = dice.some(0, 2, |_, _| true);
        let mut own = RemoveAI::start();
        let mut is_there = true;
        for _ in 0..12 {
            match own.remove_me(dice.of(&[0.3, 0.5])) {
                Some(Leaves::TurnsItsCollidersOff) => limbs.fill(false),
                Some(Leaves::IsDestroyed) => {
                    told.say("destroys fighter");
                    (is_there, limbs) = (false, vec![]);
                }
                None => {}
            }
            let shapes = list(limbs.iter().map(|is_on| yes(*is_on)));
            told.say(format_args!("{} {} {shapes}", yes(is_there), u8::from(own.is_waiting())));
        }
    });
}

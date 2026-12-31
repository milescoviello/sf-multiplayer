use std::sync::Arc;

use sf_maps::{Makes, Part, Snake, Tree, UnityRandom};
use sf_physics::math::{Transform, Vec3, vec3};
use sf_physics::{BodyId, Scene};
use sf_stage::{Side, Stage};

use crate::anatomy::Limb;
use crate::answers::{Answers, compare, list, yes};
use crate::devices::Source;
use crate::dice::Dice;
use crate::fighter::Brawl;
use crate::puppet::{heavy_piece, two_players};
use crate::snake_ai::SnakeAI;
use crate::steam_stats_and_achievements::{EAchievement, EResult};

const PIECES: usize = 3;

fn bits(value: f32) -> String {
    format!("{:08x}", (value + 0.0).to_bits())
}

fn words(value: Vec3) -> String {
    value.to_array().map(bits).join(",")
}

fn share(dice: &mut Dice, parts: f32) -> f32 {
    dice.roll(17) as f32 / parts
}

fn somewhere(dice: &mut Dice) -> Vec3 {
    let y = dice.roll(17) as f32 / 8.0;
    vec3(0.0, y, dice.roll(17) as f32 / 4.0)
}

fn snake(dice: &mut Dice) -> Tree {
    let (speed, gravity) = (dice.roll(900) as f32 / 7.0, share(dice, 3.0));
    let drawn = share(dice, 4.0);
    let pull = dice.of(&[1.0, -1.0, drawn]);
    let (pull_down, reach, bite) = (share(dice, 4.0), share(dice, 4.0), share(dice, 4.0));
    let segments = (0..PIECES as u32).collect();
    let own = Snake { head: Some(0), segments, speed, gravity, reach, sight: share(dice, 2.0), pull, pull_down, bite };
    let mut tree = heavy_piece([0.0; 3]);
    let piece = tree.nodes[0].clone();
    tree.nodes.resize(PIECES, piece);
    tree.nodes[0].parts.push(Part::Snake(own));
    tree
}

struct Hunt {
    stage: Stage,
    brawl: Brawl,
    device: u64,
    time: f32,
}

impl Hunt {
    fn begin(dice: &mut Dice) -> Self {
        let random = UnityRandom::new(dice.roll(1_000_000) as i32);
        let (is_online, is_host) = (dice.chance(), dice.chance());
        let (mut stage, mut brawl) = two_players(is_online);
        stage.random = random;
        stage.side = match (is_online, is_host) {
            (false, _) => Side::Alone,
            (true, true) => Side::Host,
            (true, false) => Side::Guest,
        };
        brawl.is_play_testing = dice.one_in(6);
        brawl.steam_stats.steam.is_initialized = true;
        brawl.steam_stats.on_user_stats_received(EResult::Ok);
        for own in &mut brawl.fighters {
            own.controller.has_control = dice.chance();
            own.health_handler.health = dice.of(&[100.0, 100.0, 3.0]);
        }
        brawl.anatomy.makes = Arc::new(Makes { spawnables: vec![snake(dice)], ..Makes::default() });
        let device = brawl.make(&mut stage, Source::Spawned(0), Transform::IDENTITY, None).expect("a snake");
        let mut made = Self { stage, brawl, device, time: 0.0 };
        for rig in made.rigs() {
            let own = &mut made.stage.scene.bodies[rig];
            (own.mass, own.inverse_mass, own.center_in_body) = (1.0, 1.0, Transform::IDENTITY);
            own.center_to_world = Transform::IDENTITY;
        }
        made
    }

    fn rigs(&self) -> Vec<BodyId> {
        let own = self.brawl.devices[&self.device].bodies().iter().flatten().copied();
        own.chain(self.brawl.fighters.iter().map(|own| own.bodies[Limb::Hip as usize])).collect()
    }

    fn change(&mut self, dice: &mut Dice) {
        let rigs = self.rigs();
        for rig in [rigs[0], rigs[PIECES], rigs[PIECES + 1]] {
            if dice.one_in(4) {
                put(&mut self.stage.scene, rig, somewhere(dice));
            }
        }
        for own in &mut self.brawl.fighters {
            own.info.is_dead ^= dice.one_in(20);
        }
        let mind = self.brawl.devices.get_mut(&self.device).and_then(|own| own.snake.as_mut()).expect("a mind");
        mind.is_dead ^= dice.one_in(40);
        if self.stage.side.is_online() && dice.one_in(6) {
            mind.ai.network_force_new_target(dice.of(&[None, Some(0), Some(1)]));
        }
        if dice.one_in(12) {
            SnakeAI::on_match_ended(&mut self.brawl, self.device);
        }
    }

    fn go_on(&mut self, dice: &mut Dice, told: &mut Answers) {
        let seconds = dice.of(&[1.0 / 64.0, 1.0 / 60.0, 0.1]);
        self.time += seconds;
        self.brawl.clock = f64::from(self.time);
        for rig in self.rigs() {
            let own = &mut self.stage.scene.bodies[rig];
            (own.push, own.kick) = (Vec3::ZERO, Vec3::ZERO);
        }
        self.change(dice);
        self.brawl.guide_the_snake(&mut self.stage, self.device, seconds);
        for (_, target) in std::mem::take(&mut self.brawl.new_snake_targets) {
            told.say(format_args!("targets {}", target.unwrap_or(255)));
        }
        self.tell(told);
    }

    fn tell(&self, told: &mut Answers) {
        for rig in self.rigs() {
            let own = &self.stage.scene.bodies[rig];
            told.say(format_args!("{} {}", words(own.push), words(own.kick)));
        }
        let own = &self.brawl.devices[&self.device].snake.as_ref().expect("a mind").ai;
        let name = |own: Option<usize>| own.map_or("nobody".into(), |own| format!("player {own}"));
        let counters = [own.snake_counter, own.reaction_counter].map(bits).join(" ");
        told.say(format_args!("{} {} {counters}", name(own.target), name(own.nearest)));
        let healths = self.brawl.fighters.iter().map(|own| bits(own.health_handler.health));
        let unlocked = [EAchievement::Snake, EAchievement::StickIrvin];
        let unlocked = unlocked.map(|own| yes(self.brawl.steam_stats.achievements[&own].is_achieved)).join(" ");
        told.say(format_args!("{} {unlocked}", list(healths)));
    }
}

fn put(scene: &mut Scene, body: BodyId, position: Vec3) {
    let rotation = scene.bodies[body].pose().rotation;
    scene.place(body, &Transform { position, rotation });
}

#[test]
fn a_snake_winds_hunts_pulls_and_bites_as_in_the_game() {
    compare("SnakeAI", |dice, told| {
        let mut hunt = Hunt::begin(dice);
        let speed = hunt.brawl.devices[&hunt.device].snake.as_ref().map(|own| own.ai.movement_speed);
        told.say(bits(speed.expect("a mind")));
        for _ in 0..40 {
            hunt.go_on(dice, told);
        }
        told.say("yes");
    });
}

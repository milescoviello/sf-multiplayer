use sf_maps::{Snake, UnityRandom};
use sf_physics::math::{Vec3, vec3};
use sf_physics::script::{cos, direction, distance};
use sf_physics::{BodyId, Push, Scene};
use sf_stage::{Luck, Side, Stage};

use crate::anatomy::Limb;
use crate::fighter::{Brawl, Fighter};
use crate::health_handler::{Damage, HealthHandler};
use crate::snake::Mind;
use crate::steam_stats_and_achievements::EAchievement;

const UP: Vec3 = vec3(0.0, 1.0, 0.0);
const DOWN: Vec3 = vec3(0.0, -1.0, 0.0);
const FORWARD: Vec3 = vec3(0.0, 0.0, 1.0);

#[derive(Clone, Debug)]
pub struct SnakeAI {
    pub target: Option<usize>,
    pub(crate) nearest: Option<usize>,
    pub(crate) life_counter: f32,
    pub(crate) movement_speed: f32,
    pub(crate) random_offset: f32,
    pub(crate) random_speed: f32,
    own: Snake,
    pub(crate) main_rig: Option<BodyId>,
    rigs: Vec<BodyId>,
    pub(crate) reaction_counter: f32,
    pub(crate) snake_counter: f32,
}

fn accelerate(scene: &mut Scene, body: BodyId, by: Vec3) {
    scene.bodies[body].shove(by, Push::Acceleration);
}

impl SnakeAI {
    pub(crate) fn awake(own: &Snake, bodies: &[Option<BodyId>], luck: (&mut Luck, &mut UnityRandom)) -> Self {
        let body = |node: &u32| bodies.get(*node as usize).copied().flatten();
        let mut made = Self {
            target: None,
            nearest: None,
            life_counter: 0.0,
            movement_speed: own.speed,
            random_offset: 0.0,
            random_speed: 0.0,
            own: own.clone(),
            main_rig: own.head.as_ref().and_then(body),
            rigs: own.segments.iter().filter_map(body).collect(),
            reaction_counter: 0.0,
            snake_counter: 0.0,
        };
        made.set_stats(luck);
        made
    }

    fn set_stats(&mut self, (luck, random): (&mut Luck, &mut UnityRandom)) {
        self.random_offset = luck.draw_whole(random, 0, [0, 10]);
        self.movement_speed *= luck.draw(random, 0, [0.9, 1.1]);
        self.random_speed = luck.draw(random, 0, [0.25, 2.0]);
    }

    /// Snakes differ in rhythm and pace by chance, which a recording of the game can only be compared without.
    pub(crate) fn calm(&mut self) {
        (self.random_offset, self.random_speed, self.movement_speed) = (0.0, 1.0, self.own.speed);
    }

    pub(crate) fn update(brawl: &mut Brawl, stage: &mut Stage, (id, snake): (u64, &mut Mind), seconds: f32) {
        let (time, is_dead) = (f64::from(brawl.clock as f32), snake.is_dead);
        let own = &mut snake.ai;
        own.life_counter += seconds;
        let Some(main_rig) = own.main_rig.filter(|_| own.life_counter >= 0.5 && !is_dead) else { return };
        if own.snake_counter > 1.0 {
            (own.snake_counter, own.target) = (0.0, None);
            if stage.side == Side::Host {
                brawl.new_snake_targets.push((id, None));
            }
        }
        let scene = &mut stage.scene;
        let since = time + f64::from(own.random_offset);
        for (index, rig) in own.rigs.iter().enumerate() {
            let phase = since * -15.0 * f64::from(own.random_speed) + index as f64;
            accelerate(scene, *rig, UP * (cos(phase as f32) - 0.3) * seconds * 3000.0);
            accelerate(scene, *rig, DOWN * own.own.gravity);
        }
        let is_dead = own.nearest.and_then(|own| brawl.fighters.get(own)).is_some_and(|own| own.info.is_dead);
        let there = |target: &usize| brawl.fighters.get(*target).is_some_and(Fighter::is_here);
        if let Some(target) = own.target.filter(there).filter(|_| !is_dead) {
            own.snake_counter += seconds;
            return own.chase(brawl, stage, (main_rig, target), seconds);
        }
        let across = cos((-since * f64::from(own.random_speed)) as f32);
        let up = cos((time + 100.0 + f64::from(own.random_offset)) as f32);
        accelerate(scene, main_rig, FORWARD * across * seconds * 4000.0);
        accelerate(scene, main_rig, UP * seconds * (up + 1.0) * own.movement_speed * 0.3);
        if brawl.is_play_testing {
            own.target = (!brawl.fighters.is_empty()).then_some(0);
            return;
        }
        let nearest = own.nearest_player(brawl, scene, main_rig);
        own.nearest = nearest.or(own.nearest);
        match stage.side {
            Side::Alone | Side::Server => own.target = nearest.or(own.target),
            Side::Host => brawl.new_snake_targets.extend(nearest.map(|player| (id, Some(player)))),
            Side::Guest => {}
        }
    }

    pub(crate) fn on_match_ended(brawl: &mut Brawl, id: u64) {
        let snake = brawl.devices.get(&id).and_then(|device| device.snake.as_ref());
        let hunted = snake.and_then(|snake| brawl.fighters.get(snake.ai.nearest?));
        if hunted.is_some_and(|own| own.controller.has_control && own.health_handler.health > 0.0) {
            brawl.steam_stats.unlock_achievement(EAchievement::StickIrvin);
        }
    }

    pub fn network_force_new_target(&mut self, player: Option<usize>) {
        self.target = player;
    }

    fn nearest_player(&self, brawl: &Brawl, scene: &Scene, main_rig: BodyId) -> Option<usize> {
        let from = scene.bodies[main_rig].pose().position;
        let (mut nearest, mut found) = (100.0, None);
        let alive = brawl.fighters.iter().enumerate().filter(|(_, own)| !own.info.is_dead && own.is_here());
        for (index, player) in alive {
            let away = distance(from, scene.bodies[player.bodies[Limb::Hip as usize]].pose().position);
            if away < nearest && away < self.own.sight {
                (nearest, found) = (away, Some(index));
            }
        }
        found
    }

    fn chase(&mut self, brawl: &mut Brawl, stage: &mut Stage, (main_rig, target): (BodyId, usize), seconds: f32) {
        let scene = &mut stage.scene;
        let hip = brawl.fighters[target].bodies[Limb::Hip as usize];
        let (at, there) = (scene.bodies[main_rig].pose().position, scene.bodies[hip].pose().position);
        if there.z < at.z {
            accelerate(scene, main_rig, FORWARD * seconds * -self.movement_speed);
        }
        if there.z > at.z {
            accelerate(scene, main_rig, FORWARD * seconds * self.movement_speed);
        }
        if there.y > at.y {
            accelerate(scene, main_rig, UP * seconds * self.movement_speed * 0.5);
        }
        let Snake { reach: range_multiplier, pull: player_force_multiplier, pull_down, bite, .. } = self.own;
        let (away, toward) = (distance(at, there), direction(at - there));
        if away >= range_multiplier + 0.5 {
            if self.reaction_counter > 0.0 {
                self.reaction_counter -= seconds;
            }
            return;
        }
        if away < range_multiplier {
            accelerate(scene, hip, toward * player_force_multiplier * seconds * 60_000.0 * 0.5);
            accelerate(scene, hip, DOWN * seconds * 60_000.0 * pull_down * 0.5);
        }
        self.reaction_counter += seconds;
        let bitten = self.nearest.filter(|nearest| brawl.fighters[*nearest].controller.has_control);
        if let Some(bitten) = bitten.filter(|_| self.reaction_counter > 0.4) {
            let force = player_force_multiplier.abs();
            scene.bodies[hip].shove(toward * -250.0 * force * 0.5, Push::Velocity);
            scene.bodies[main_rig].shove(toward * -50.0 * force * 0.5, Push::Velocity);
            let was_alive = brawl.fighters[bitten].health_handler.health > 0.0;
            HealthHandler::take_damage(brawl, stage, bitten, Damage::by_nobody(5.0 * bite));
            if was_alive && brawl.fighters[bitten].health_handler.health <= 0.0 {
                brawl.steam_stats.unlock_achievement(EAchievement::Snake);
            }
            self.reaction_counter = 0.0;
        }
    }
}

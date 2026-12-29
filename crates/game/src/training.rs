use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use sf_characters::{BulletState, CharacterStats, Input, Limb};
use sf_maps::Hazard;
use sf_physics::Cast;
use sf_physics::math::{Vec3, vec3};
use sf_world::GameFiles;

use crate::controller_handler::{Device, MAX_PLAYERS};
use crate::game::{Controls, Game, Happening, Passed};

const DEVICES: [Device; 4] = [Device::Keyboard, Device::Gamepad(0), Device::Gamepad(1), Device::Gamepad(2)];
pub const OBSERVATION_PLAYERS: usize = 4;
pub const OBSERVATION_PROJECTILES: usize = 64;
pub const OBSERVATION_LOOSE_WEAPONS: usize = 64;
pub const OBSERVATION_GROUND_RAYS: usize = 16;
pub const OBSERVATION_FLOATS_PER_PLAYER: usize = 160;
pub const OBSERVATION_FLOATS: usize = 4
    + OBSERVATION_PLAYERS * OBSERVATION_FLOATS_PER_PLAYER
    + OBSERVATION_PROJECTILES * 8
    + OBSERVATION_LOOSE_WEAPONS * 7;
const GROUND_RAY_REACH: f32 = 50.0;
const AIM_EPSILON: f32 = 1e-6;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HeldObservation {
    pub weapon: usize,
    pub bullets_left: i64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GroundObservation {
    pub distance: f32,
    pub lava: bool,
    pub deadly: bool,
    pub position: [f32; 3],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlayerObservation {
    pub slot: usize,
    pub health: f32,
    pub position: [f32; 3],
    pub velocity: [f32; 3],
    pub limbs: [[f32; 3]; 14],
    pub aim: [f32; 3],
    pub is_dead: bool,
    pub is_grounded: bool,
    pub since_grounded: f32,
    pub since_fallen: f32,
    pub since_wall: f32,
    pub is_blocking: bool,
    pub block_force: f32,
    pub fighting_counter: f32,
    pub held_weapon: Option<HeldObservation>,
    pub ground: [GroundObservation; OBSERVATION_GROUND_RAYS],
}

impl Default for PlayerObservation {
    fn default() -> Self {
        Self {
            slot: 0,
            health: 0.0,
            position: [0.0; 3],
            velocity: [0.0; 3],
            limbs: [[0.0; 3]; 14],
            aim: [0.0; 3],
            is_dead: false,
            is_grounded: false,
            since_grounded: 0.0,
            since_fallen: 0.0,
            since_wall: 0.0,
            is_blocking: false,
            block_force: 0.0,
            fighting_counter: 0.0,
            held_weapon: None,
            ground: std::array::from_fn(|_| GroundObservation::default()),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ProjectileObservation {
    pub position: [f32; 3],
    pub velocity: [f32; 3],
    pub shooter: Option<usize>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct LooseObservation {
    pub weapon: usize,
    pub position: [f32; 3],
    pub velocity: [f32; 3],
}

#[derive(Clone, Debug, PartialEq)]
pub struct Observation {
    pub observer: usize,
    pub players: [Option<PlayerObservation>; OBSERVATION_PLAYERS],
    pub player_count: usize,
    pub projectiles: [Option<ProjectileObservation>; OBSERVATION_PROJECTILES],
    pub projectile_count: usize,
    pub loose_weapons: [Option<LooseObservation>; OBSERVATION_LOOSE_WEAPONS],
    pub loose_count: usize,
    pub map: u32,
}

impl Observation {
    fn new(observer: usize, map: u32) -> Self {
        Self {
            observer,
            players: std::array::from_fn(|_| None),
            player_count: 0,
            projectiles: std::array::from_fn(|_| None),
            projectile_count: 0,
            loose_weapons: std::array::from_fn(|_| None),
            loose_count: 0,
            map,
        }
    }

    pub fn write_into(&self, output: &mut [f32]) -> Result<(), String> {
        if output.len() != OBSERVATION_FLOATS {
            return Err(format!("observation buffer needs {OBSERVATION_FLOATS} floats, got {}", output.len()));
        }
        let mut at = 0;
        let mut put = |value: f32| {
            output[at] = value;
            at += 1;
        };
        put(self.map as f32);
        put(self.player_count as f32);
        put(self.projectile_count as f32);
        put(self.loose_count as f32);
        for player in self.players.iter().take(OBSERVATION_PLAYERS) {
            let Some(player) = player else {
                put(-1.0);
                for _ in 1..OBSERVATION_FLOATS_PER_PLAYER {
                    put(0.0);
                }
                continue;
            };
            put(player.slot as f32);
            put(player.health);
            for value in player.position {
                put(value);
            }
            for value in player.velocity {
                put(value);
            }
            for limb in player.limbs {
                for (axis, value) in limb.into_iter().enumerate() {
                    put(player.position[axis] + value);
                }
            }
            for value in player.aim {
                put(value);
            }
            put(player.is_dead as u8 as f32);
            put(player.is_grounded as u8 as f32);
            put(player.since_grounded);
            put(player.since_fallen);
            put(player.since_wall);
            put(player.is_blocking as u8 as f32);
            put(player.block_force);
            put(player.fighting_counter);
            if let Some(held) = player.held_weapon {
                put(1.0);
                put(held.weapon as f32);
                put(held.bullets_left as f32);
            } else {
                put(0.0);
                put(-1.0);
                put(0.0);
            }
            for ground in player.ground {
                put(ground.distance);
                put(ground.lava as u8 as f32);
                put(ground.deadly as u8 as f32);
                for value in ground.position {
                    put(value);
                }
            }
        }
        for projectile in self.projectiles.iter().take(OBSERVATION_PROJECTILES) {
            if let Some(projectile) = projectile {
                for value in projectile.position {
                    put(value);
                }
                for value in projectile.velocity {
                    put(value);
                }
                put(projectile.shooter.map_or(-1.0, |shooter| shooter as f32));
            } else {
                for _ in 0..8 {
                    put(0.0);
                }
            }
        }
        for loose in self.loose_weapons.iter().take(OBSERVATION_LOOSE_WEAPONS) {
            if let Some(loose) = loose {
                for value in loose.position {
                    put(value);
                }
                for value in loose.velocity {
                    put(value);
                }
                put(loose.weapon as f32);
            } else {
                for _ in 0..7 {
                    put(0.0);
                }
            }
        }
        debug_assert_eq!(at, OBSERVATION_FLOATS);
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Action {
    pub input: Input,
    pub reaction_seconds: f32,
    pub max_aim_turn: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PlayerReward {
    pub damage_dealt: f32,
    pub damage_taken: f32,
    pub kills: u32,
    pub deaths: u32,
    pub falls: u32,
    pub bullets_hit: u32,
    pub bullets_missed: u32,
    pub bullets_shot: u32,
    pub blocks: u32,
    pub punches_landed: u32,
    pub weapons_picked_up: u32,
    pub died: bool,
    pub round_won: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Reward {
    pub players: Vec<PlayerReward>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct QueuedAction {
    action: Action,
    due_step: u64,
}

#[derive(Clone)]
pub struct TrainingMatch {
    game: Game,
    initial: Game,
    devices: Vec<Device>,
    started: bool,
    used_actions: bool,
    action_queues: Vec<Vec<QueuedAction>>,
    last_inputs: Vec<Input>,
    last_aim: Vec<[f32; 2]>,
    step: u64,
    health_before: Vec<f32>,
    stats_before: Vec<CharacterStats>,
}

impl TrainingMatch {
    pub fn new(files: Arc<GameFiles>, seed: i32, players: usize) -> Result<Self, String> {
        if !(1..=MAX_PLAYERS).contains(&players) {
            return Err(format!("a training match needs 1 to {MAX_PLAYERS} players"));
        }
        let game = Game::new(files, seed)?;
        let devices = DEVICES[..players].to_vec();
        let last_inputs = vec![Input::default(); players];
        let action_queues = vec![Vec::new(); players];
        let last_aim = vec![[0.0; 2]; players];
        let health_before = game.brawl.fighters.iter().map(|fighter| fighter.health_handler.health).collect();
        let stats_before = game.brawl.fighters.iter().map(|fighter| fighter.stats).collect();
        Ok(Self {
            initial: game.clone(),
            game,
            devices,
            started: false,
            used_actions: false,
            action_queues,
            last_inputs,
            last_aim,
            step: 0,
            health_before,
            stats_before,
        })
    }

    pub fn reset(&mut self) {
        self.game = self.initial.clone();
        self.started = false;
        self.used_actions = false;
        for queue in &mut self.action_queues {
            queue.clear();
        }
        self.last_inputs.fill(Input::default());
        self.last_aim.fill([0.0; 2]);
        self.step = 0;
        self.health_before = self.game.brawl.fighters.iter().map(|fighter| fighter.health_handler.health).collect();
        self.stats_before = self.game.brawl.fighters.iter().map(|fighter| fighter.stats).collect();
    }

    pub fn step(&mut self, inputs: &[Input]) -> Result<(), String> {
        self.health_before = self.game.brawl.fighters.iter().map(|fighter| fighter.health_handler.health).collect();
        self.stats_before = self.game.brawl.fighters.iter().map(|fighter| fighter.stats).collect();
        let controls = self.controls(inputs)?;
        let seconds = self.game.files.pack.physics.step_seconds;
        self.advance(Passed { seconds, unscaled_seconds: seconds, realtime_seconds: seconds }, &controls);
        Ok(())
    }

    pub fn frame(&mut self, inputs: &[Input], unscaled_seconds: f32) -> Result<(), String> {
        self.health_before = self.game.brawl.fighters.iter().map(|fighter| fighter.health_handler.health).collect();
        self.stats_before = self.game.brawl.fighters.iter().map(|fighter| fighter.stats).collect();
        let controls = self.controls(inputs)?;
        let passed = self.game.passed_in(unscaled_seconds);
        self.advance(passed, &controls);
        Ok(())
    }

    fn controls(&self, inputs: &[Input]) -> Result<Controls, String> {
        if inputs.len() != self.devices.len() {
            return Err(format!("expected {} player inputs, got {}", self.devices.len(), inputs.len()));
        }
        Ok(Controls {
            pressed: if self.started { Vec::new() } else { self.devices.clone() },
            inputs: self.devices.iter().copied().zip(inputs.iter().copied()).collect(),
        })
    }

    fn advance(&mut self, passed: Passed, controls: &Controls) {
        self.game.fixed_update(&passed);
        self.game.update(&passed, controls);
        self.game.late_update();
        self.started = true;
    }

    pub fn end_of_frame(&mut self) {
        self.game.end_of_frame();
    }

    pub fn game(&self) -> &Game {
        &self.game
    }

    pub fn game_mut(&mut self) -> &mut Game {
        &mut self.game
    }

    pub fn observe(&mut self, observer: usize) -> Result<Observation, String> {
        let game = &mut self.game;
        let scene = &mut game.stage.scene;
        let brawl = &game.brawl;
        let controllers = &game.controller_handler.players;
        let observer_player = controllers
            .iter()
            .find(|player| player.player_id == observer)
            .ok_or_else(|| format!("no player {observer}"))?;
        let observer_hip = observer_player.fighter;
        let observer_position =
            scene.bodies[brawl.fighters[observer_hip].bodies[Limb::Hip as usize]].center_to_world.position;
        let mut observation = Observation::new(observer, game.manager.last_map_number);
        observation.player_count = controllers.len();
        observation.projectile_count = brawl
            .volleys
            .iter()
            .map(|volley| volley.bullets.iter().filter(|bullet| bullet.state != BulletState::Gone).count())
            .sum();
        observation.loose_count = brawl.loose.len();
        for (index, player) in controllers.iter().take(OBSERVATION_PLAYERS).enumerate() {
            let fighter = &brawl.fighters[player.fighter];
            let hip = fighter.bodies[Limb::Hip as usize];
            let hip_position = scene.bodies[hip].center_to_world.position;
            let mut own = PlayerObservation {
                slot: player.player_id,
                health: fighter.health_handler.health,
                position: (hip_position - observer_position).to_array(),
                velocity: scene.bodies[hip].velocity.to_array(),
                aim: fighter.aim.forward.to_array(),
                is_dead: fighter.info.is_dead,
                is_grounded: fighter.info.is_grounded,
                since_grounded: fighter.info.since_grounded,
                since_fallen: fighter.info.since_fallen,
                since_wall: fighter.info.since_wall,
                is_blocking: fighter.block_handler.is_blocking,
                block_force: fighter.block_handler.block_force,
                fighting_counter: fighter.fighting.counter,
                held_weapon: fighter
                    .held
                    .as_ref()
                    .map(|held| HeldObservation { weapon: held.weapon, bullets_left: held.bullets_left() }),
                ..PlayerObservation::default()
            };
            for (limb_index, limb) in Limb::ALL.iter().enumerate() {
                let body = fighter.bodies[*limb as usize];
                own.limbs[limb_index] = (scene.bodies[body].center_to_world.position - hip_position).to_array();
            }
            for (ray, ground) in own.ground.iter_mut().enumerate().take(OBSERVATION_GROUND_RAYS) {
                let angle = ray as f32 * std::f32::consts::TAU / OBSERVATION_GROUND_RAYS as f32;
                let along = vec3(0.0, angle.cos(), angle.sin());
                let cast = Cast { from: hip_position, along, reach: GROUND_RAY_REACH, radius: 0.0 };
                let (distance, point, lava, deadly) = match scene.nearest(&cast, |shape| shape.body.is_none()) {
                    Some((shape, hit)) => {
                        let hazard = brawl.hazards.get(&shape);
                        (
                            hit.distance,
                            hit.point,
                            matches!(hazard, Some(Hazard::Lava)),
                            matches!(hazard, Some(Hazard::Kill | Hazard::Edge)),
                        )
                    }
                    None => (GROUND_RAY_REACH, hip_position + along * GROUND_RAY_REACH, false, false),
                };
                *ground =
                    GroundObservation { distance, lava, deadly, position: (point - observer_position).to_array() };
            }
            observation.players[index] = Some(own);
        }
        let mut written = 0;
        for volley in &brawl.volleys {
            for bullet in &volley.bullets {
                if bullet.state == BulletState::Gone {
                    continue;
                }
                if written < OBSERVATION_PROJECTILES {
                    observation.projectiles[written] = Some(ProjectileObservation {
                        position: (bullet.at - observer_position).to_array(),
                        velocity: bullet.velocity().to_array(),
                        shooter: volley.shooter,
                    });
                    written += 1;
                }
            }
        }
        written = 0;
        for (body, loose) in &brawl.loose {
            if written < OBSERVATION_LOOSE_WEAPONS {
                let body = &scene.bodies[*body];
                observation.loose_weapons[written] = Some(LooseObservation {
                    weapon: loose.weapon,
                    position: (body.center_to_world.position - observer_position).to_array(),
                    velocity: body.velocity.to_array(),
                });
                written += 1;
            }
        }
        Ok(observation)
    }

    pub fn write_observation(&mut self, observer: usize, output: &mut [f32]) -> Result<(), String> {
        self.observe(observer)?.write_into(output)
    }

    pub fn act(&mut self, actions: &[Action]) -> Result<Reward, String> {
        self.used_actions = true;
        if actions.len() != self.devices.len() {
            return Err(format!("expected {} player actions, got {}", self.devices.len(), actions.len()));
        }
        let seconds = self.game.files.pack.physics.step_seconds;
        let mut inputs = Vec::with_capacity(actions.len());
        for (index, action) in actions.iter().copied().enumerate() {
            if !action.reaction_seconds.is_finite()
                || action.reaction_seconds < 0.0
                || !action.max_aim_turn.is_finite()
                || action.max_aim_turn < 0.0
            {
                return Err("action limits must be finite and nonnegative".into());
            }
            let delay_steps = (action.reaction_seconds / seconds).ceil().max(0.0) as u64;
            self.action_queues[index].push(QueuedAction { action, due_step: self.step + delay_steps });
            let queued = self.action_queues[index]
                .iter()
                .enumerate()
                .filter(|(_, queued)| queued.due_step <= self.step)
                .min_by_key(|(index, queued)| (queued.due_step, *index))
                .map(|(index, _)| index);
            let input = if let Some(queued) = queued {
                let queued = self.action_queues[index].remove(queued);
                let mut input = queued.action.input;
                input.aim =
                    turn_aim(self.last_aim[index], input.aim, queued.action.max_aim_turn.to_radians() * seconds);
                self.last_aim[index] = input.aim;
                input
            } else {
                Input::default()
            };
            self.last_inputs[index] = input;
            inputs.push(input);
        }
        self.step += 1;
        self.step(&inputs)?;
        Ok(self.reward())
    }

    pub fn reward(&self) -> Reward {
        let mut reward = Reward { players: vec![PlayerReward::default(); self.game.controller_handler.players.len()] };
        let player_index =
            |fighter: usize| self.game.controller_handler.players.iter().position(|player| player.fighter == fighter);
        let mut damage_taken = vec![0.0; self.game.brawl.fighters.len()];
        for (index, fighter) in self.game.brawl.fighters.iter().enumerate() {
            let current = fighter.health_handler.health;
            let before = self.health_before.get(index).copied().unwrap_or(current);
            damage_taken[index] = (before - current).max(0.0);
            if let Some(index) = player_index(index) {
                reward.players[index].damage_taken = damage_taken[index];
            }
        }
        for (index, fighter) in self.game.brawl.fighters.iter().enumerate() {
            let before = self.stats_before.get(index).copied().unwrap_or(fighter.stats);
            let stats = fighter.stats;
            if let Some(player) = player_index(index) {
                let own = &mut reward.players[player];
                own.kills = stats.kills.saturating_sub(before.kills);
                own.deaths = stats.deaths.saturating_sub(before.deaths);
                own.falls = stats.falls.saturating_sub(before.falls);
                own.bullets_hit = stats.bullets_hit.saturating_sub(before.bullets_hit);
                own.bullets_missed = stats.bullets_missed.saturating_sub(before.bullets_missed);
                own.bullets_shot = stats.bullets_shot.saturating_sub(before.bullets_shot);
                own.blocks = stats.blocks.saturating_sub(before.blocks);
                own.punches_landed = stats.punches_landed.saturating_sub(before.punches_landed);
                own.weapons_picked_up = stats.weapons_picked_up.saturating_sub(before.weapons_picked_up);
                own.died = own.deaths > 0;
            }
            if let Some(damager) = fighter.controller.damager
                && let Some(killer) = player_index(damager)
            {
                reward.players[killer].damage_dealt += damage_taken[index];
            }
        }
        for happening in &self.game.happened {
            if let Happening::Won { winner: Some(winner), .. } = happening
                && let Some(player) = player_index(*winner)
            {
                reward.players[player].round_won = true;
            }
        }
        reward
    }

    pub fn step_many(
        matches: &mut [TrainingMatch],
        actions: &[Vec<Action>],
        observers: &[usize],
    ) -> Result<Vec<(Observation, Reward)>, String> {
        if matches.len() != actions.len() || matches.len() != observers.len() {
            return Err("each match needs its own actions and observer".into());
        }
        std::thread::scope(|scope| {
            let running: Vec<_> = matches
                .iter_mut()
                .zip(actions)
                .zip(observers)
                .map(|((match_, actions), observer)| {
                    scope.spawn(move || -> Result<(Observation, Reward), String> {
                        let reward = match_.act(actions)?;
                        let observation = match_.observe(*observer)?;
                        Ok((observation, reward))
                    })
                })
                .collect();
            let mut result = Vec::with_capacity(running.len());
            for running in running {
                result.push(running.join().map_err(|_| "a training match crashed".to_string())??);
            }
            Ok(result)
        })
    }

    pub fn fingerprint(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        self.note(&mut hasher);
        hasher.finish()
    }

    pub fn note(&self, hasher: &mut impl Hasher) {
        let game = &self.game;
        game.random.clone().next_state().hash(hasher);
        game.clock.time.to_bits().hash(hasher);
        game.clock.fixed_time.to_bits().hash(hasher);
        game.time.manager_time.to_bits().hash(hasher);
        game.time.pause_time.to_bits().hash(hasher);
        game.time.time_scale.to_bits().hash(hasher);
        game.manager.match_time.to_bits().hash(hasher);
        game.manager.random_weapon_counter.to_bits().hash(hasher);
        game.manager.last_map_number.hash(hasher);
        game.manager.in_fight.hash(hasher);
        game.manager.still_in_menu.hash(hasher);
        game.manager.players_alive.hash(hasher);
        for fighter in &game.brawl.fighters {
            fighter.health_handler.health.to_bits().hash(hasher);
            fighter.info.is_dead.hash(hasher);
        }
        for input in &self.last_inputs {
            hash_input(input, hasher, self.used_actions);
        }
        if self.used_actions {
            for (index, fighter) in game.brawl.fighters.iter().enumerate() {
                hash_stats(&fighter.stats, hasher);
                if let Some(before) = self.stats_before.get(index) {
                    hash_stats(before, hasher);
                }
            }
            for aim in &self.last_aim {
                for part in aim {
                    part.to_bits().hash(hasher);
                }
            }
            for queue in &self.action_queues {
                for queued in queue {
                    hash_input(&queued.action.input, hasher, true);
                    queued.action.reaction_seconds.to_bits().hash(hasher);
                    queued.action.max_aim_turn.to_bits().hash(hasher);
                    queued.due_step.hash(hasher);
                }
            }
        }
        self.note_physics(hasher);
    }

    pub fn note_physics(&self, hasher: &mut impl Hasher) {
        let scene = &self.game.stage.scene;
        for body in &scene.bodies {
            let (place, turn) = (body.center_to_world.position, body.center_to_world.rotation);
            let parts = [place, body.velocity, body.spin].into_iter().flat_map(Vec3::to_array);
            for part in parts.chain([turn.x, turn.y, turn.z, turn.w]) {
                part.to_bits().hash(hasher);
            }
        }
        for touch in scene.touches() {
            touch.shapes.hash(hasher);
        }
    }
}

fn hash_stats(stats: &CharacterStats, hasher: &mut impl Hasher) {
    stats.wins.hash(hasher);
    stats.kills.hash(hasher);
    stats.deaths.hash(hasher);
    stats.suicides.hash(hasher);
    stats.falls.hash(hasher);
    stats.crown_steals.hash(hasher);
    stats.bullets_hit.hash(hasher);
    stats.bullets_missed.hash(hasher);
    stats.bullets_shot.hash(hasher);
    stats.blocks.hash(hasher);
    stats.punches_landed.hash(hasher);
    stats.weapons_picked_up.hash(hasher);
}

fn turn_aim(previous: [f32; 2], wanted: [f32; 2], max_radians: f32) -> [f32; 2] {
    let previous_length = (previous[0] * previous[0] + previous[1] * previous[1]).sqrt();
    let wanted_length = (wanted[0] * wanted[0] + wanted[1] * wanted[1]).sqrt();
    if wanted_length <= AIM_EPSILON {
        return previous;
    }
    if previous_length <= AIM_EPSILON {
        return wanted;
    }
    let previous_angle = previous[1].atan2(previous[0]);
    let wanted_angle = wanted[1].atan2(wanted[0]);
    let difference =
        (wanted_angle - previous_angle + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
    let turned =
        if difference.abs() <= max_radians { wanted_angle } else { previous_angle + difference.signum() * max_radians };
    [turned.cos() * wanted_length, turned.sin() * wanted_length]
}

fn hash_input(input: &Input, hasher: &mut impl Hasher, include_device: bool) {
    for part in input.movement.into_iter().chain(input.aim) {
        part.to_bits().hash(hasher);
    }
    input.jump_pressed.hash(hasher);
    input.punch_pressed.hash(hasher);
    input.punch_held.hash(hasher);
    input.throw_pressed.hash(hasher);
    input.block_held.hash(hasher);
    if include_device {
        input.is_keyboard.hash(hasher);
        input.mouse.is_some().hash(hasher);
        if let Some(mouse) = input.mouse {
            for part in mouse {
                part.to_bits().hash(hasher);
            }
        }
    }
}

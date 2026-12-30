use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;
use std::thread::available_parallelism;

use sf_characters::{CharacterStats, Input};
use sf_physics::Cast;
use sf_physics::math::Vec3;
use sf_world::GameFiles;

use crate::controller_handler::{Device, MAX_PLAYERS};
use crate::game::{Controls, Game, Passed};
use crate::observation::{self, GroundObservation, OBSERVATION_FLOATS, OBSERVATION_GROUND_RAYS};
use crate::reward::{self, Reward};

const DEVICES: [Device; 4] = [Device::Keyboard, Device::Gamepad(0), Device::Gamepad(1), Device::Gamepad(2)];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Action {
    pub input: Input,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ActionLimits {
    pub reaction_seconds: f32,
    pub max_aim_turn_degrees_per_second: f32,
}

impl Default for ActionLimits {
    fn default() -> Self {
        Self { reaction_seconds: 0.0, max_aim_turn_degrees_per_second: 1000.0 }
    }
}

#[derive(Clone)]
pub struct TrainingMatch {
    game: Game,
    initial: Game,
    devices: Vec<Device>,
    started: bool,
    used_actions: bool,
    action_queues: Vec<Vec<Input>>,
    last_inputs: Vec<Input>,
    last_aim: Vec<[f32; 2]>,
    step: u64,
    health_before: Vec<f32>,
    stats_before: Vec<CharacterStats>,
    ground_cache: Vec<[GroundObservation; OBSERVATION_GROUND_RAYS]>,
    ray_casts: Vec<Cast>,
    excluded_bodies: Vec<bool>,
    reaction_steps: Vec<usize>,
    max_aim_turn_degrees_per_second: Vec<f32>,
}

impl TrainingMatch {
    pub fn new(files: Arc<GameFiles>, seed: i32, players: usize) -> Result<Self, String> {
        Self::new_with_limits(files, seed, players, &vec![ActionLimits::default(); players])
    }

    pub fn new_with_limits(
        files: Arc<GameFiles>,
        seed: i32,
        players: usize,
        limits: &[ActionLimits],
    ) -> Result<Self, String> {
        if !(1..=MAX_PLAYERS).contains(&players) {
            return Err(format!("a training match needs 1 to {MAX_PLAYERS} players"));
        }
        if limits.len() != players {
            return Err(format!("expected {players} action limits, got {}", limits.len()));
        }
        let game = Game::new(files, seed)?;
        let seconds = game.files.pack.physics.step_seconds;
        let mut reaction_steps = Vec::with_capacity(players);
        let mut action_queues = Vec::with_capacity(players);
        let mut max_aim_turn_degrees_per_second = Vec::with_capacity(players);
        for limit in limits {
            if !limit.reaction_seconds.is_finite()
                || limit.reaction_seconds < 0.0
                || !limit.max_aim_turn_degrees_per_second.is_finite()
                || limit.max_aim_turn_degrees_per_second < 0.0
            {
                return Err("action limits must be finite and nonnegative".into());
            }
            let delay = (limit.reaction_seconds / seconds).ceil().max(0.0) as usize;
            reaction_steps.push(delay);
            action_queues.push(vec![Input::default(); delay + 1]);
            max_aim_turn_degrees_per_second.push(limit.max_aim_turn_degrees_per_second);
        }
        let devices = DEVICES[..players].to_vec();
        let last_inputs = vec![Input::default(); players];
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
            ground_cache: Vec::new(),
            ray_casts: Vec::new(),
            excluded_bodies: Vec::new(),
            reaction_steps,
            max_aim_turn_degrees_per_second,
        })
    }

    pub fn reset(&mut self) {
        self.game = self.initial.clone();
        self.started = false;
        self.used_actions = false;
        for queue in &mut self.action_queues {
            queue.fill(Input::default());
        }
        self.last_inputs.fill(Input::default());
        self.last_aim.fill([0.0; 2]);
        self.step = 0;
        self.health_before = self.game.brawl.fighters.iter().map(|fighter| fighter.health_handler.health).collect();
        self.stats_before = self.game.brawl.fighters.iter().map(|fighter| fighter.stats).collect();
        self.ground_cache.clear();
    }

    pub fn step(&mut self, inputs: &[Input]) -> Result<(), String> {
        self.health_before = self.game.brawl.fighters.iter().map(|fighter| fighter.health_handler.health).collect();
        self.stats_before = self.game.brawl.fighters.iter().map(|fighter| fighter.stats).collect();
        let controls = self.controls(inputs)?;
        let seconds = self.game.files.pack.physics.step_seconds;
        let passed = Passed { seconds, unscaled_seconds: seconds, realtime_seconds: seconds, pause_time: 1.0 };
        self.advance(passed, &controls);
        self.ground_cache.clear();
        Ok(())
    }

    pub fn frame(&mut self, inputs: &[Input], unscaled_seconds: f32) -> Result<(), String> {
        self.health_before = self.game.brawl.fighters.iter().map(|fighter| fighter.health_handler.health).collect();
        self.stats_before = self.game.brawl.fighters.iter().map(|fighter| fighter.stats).collect();
        let controls = self.controls(inputs)?;
        let passed = self.game.passed_in(unscaled_seconds);
        self.advance(passed, &controls);
        self.ground_cache.clear();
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
        self.ground_cache.clear();
    }

    pub fn game(&self) -> &Game {
        &self.game
    }

    pub fn game_mut(&mut self) -> &mut Game {
        self.ground_cache.clear();
        &mut self.game
    }

    fn ensure_ground_cache(&mut self) {
        if self.ground_cache.len() != self.game.controller_handler.players.len() {
            observation::cache_ground_rays(
                &mut self.game,
                &mut self.ground_cache,
                &mut self.ray_casts,
                &mut self.excluded_bodies,
            );
        }
    }

    pub fn write_observation(&mut self, observer: usize, output: &mut [f32]) -> Result<(), String> {
        self.ensure_ground_cache();
        observation::write_observation(&mut self.game, observer, &self.ground_cache, output)
    }

    pub fn act(&mut self, actions: &[Action]) -> Result<Reward, String> {
        self.used_actions = true;
        if actions.len() != self.devices.len() {
            return Err(format!("expected {} player actions, got {}", self.devices.len(), actions.len()));
        }
        let seconds = self.game.files.pack.physics.step_seconds;
        let mut inputs = Vec::with_capacity(actions.len());
        for (index, action) in actions.iter().enumerate() {
            let queue = &mut self.action_queues[index];
            let len = queue.len();
            let write = self.step as usize % len;
            let read = (self.step as usize + 1) % len;
            queue[write] = action.input;
            let mut input = queue[read];
            if input.aim[0].abs() > 1e-6 || input.aim[1].abs() > 1e-6 {
                input.aim = turn_aim(
                    self.last_aim[index],
                    input.aim,
                    self.max_aim_turn_degrees_per_second[index].to_radians() * seconds,
                );
                self.last_aim[index] = input.aim;
            }
            self.last_inputs[index] = input;
            inputs.push(input);
        }
        self.step += 1;
        self.step(&inputs)?;
        Ok(self.reward())
    }

    pub fn reward(&self) -> Reward {
        reward::calculate(&self.game, &self.health_before, &self.stats_before)
    }

    pub fn step_many(
        matches: &mut [TrainingMatch],
        actions: &[Vec<Action>],
        observer_ids: &[usize],
        observations: &mut [f32],
        rewards: &mut [Reward],
    ) -> Result<(), String> {
        if matches.len() != actions.len()
            || matches.len() != rewards.len()
            || observer_ids.is_empty()
            || observations.len() != matches.len() * observer_ids.len() * OBSERVATION_FLOATS
        {
            return Err("each match needs its own actions, observer, observation buffer and reward".into());
        }
        if matches.is_empty() {
            return Ok(());
        }
        let match_count = matches.len();
        let workers = available_parallelism().map_err(|error| error.to_string())?.get().min(match_count);
        let chunk_size = match_count.div_ceil(workers);
        let mut observation_chunks = observations.chunks_mut(chunk_size * observer_ids.len() * OBSERVATION_FLOATS);
        let mut reward_chunks = rewards.chunks_mut(chunk_size);
        std::thread::scope(|scope| {
            let mut handles = Vec::new();
            for (worker, match_chunk) in matches.chunks_mut(chunk_size).enumerate() {
                let start = worker * chunk_size;
                let end = start + match_chunk.len();
                let actions_chunk = &actions[start..end];
                let observations_chunk = observation_chunks.next().expect("observation chunk");
                let rewards_chunk = reward_chunks.next().expect("reward chunk");
                handles.push(scope.spawn(move || -> Result<(), String> {
                    for (index, match_) in match_chunk.iter_mut().enumerate() {
                        rewards_chunk[index] = match_.act(&actions_chunk[index])?;
                        for (observer_index, observer) in observer_ids.iter().enumerate() {
                            let start = (index * observer_ids.len() + observer_index) * OBSERVATION_FLOATS;
                            match_.write_observation(
                                *observer,
                                &mut observations_chunk[start..start + OBSERVATION_FLOATS],
                            )?;
                        }
                    }
                    Ok(())
                }));
            }
            for handle in handles {
                handle.join().map_err(|_| "a training match crashed".to_string())??;
            }
            Ok(())
        })
    }

    pub fn fingerprint(&self) -> u64 {
        let mut hasher = DefaultHasher::new();
        self.note(&mut hasher);
        hasher.finish()
    }

    pub fn note(&self, hasher: &mut impl Hasher) {
        let game = &self.game;
        game.stage.random.clone().next_state().hash(hasher);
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
            for aim in &self.last_aim {
                for part in aim {
                    part.to_bits().hash(hasher);
                }
            }
            for (index, fighter) in game.brawl.fighters.iter().enumerate() {
                reward::hash_stats(&fighter.stats, hasher);
                if let Some(before) = self.stats_before.get(index) {
                    reward::hash_stats(before, hasher);
                }
            }
            for queue in &self.action_queues {
                for input in queue {
                    hash_input(input, hasher, true);
                }
            }
            for steps in &self.reaction_steps {
                steps.hash(hasher);
            }
            for limit in &self.max_aim_turn_degrees_per_second {
                limit.to_bits().hash(hasher);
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

fn turn_aim(previous: [f32; 2], wanted: [f32; 2], max_radians: f32) -> [f32; 2] {
    let previous_length = (previous[0] * previous[0] + previous[1] * previous[1]).sqrt();
    let wanted_length = (wanted[0] * wanted[0] + wanted[1] * wanted[1]).sqrt();
    if wanted_length <= 1e-6 {
        return previous;
    }
    if previous_length <= 1e-6 {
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

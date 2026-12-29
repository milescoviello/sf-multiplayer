use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::sync::Arc;

use sf_characters::Input;
use sf_physics::math::Vec3;
use sf_world::GameFiles;

use crate::controller_handler::{Device, MAX_PLAYERS};
use crate::game::{Controls, Game, Passed};

const DEVICES: [Device; 4] = [Device::Keyboard, Device::Gamepad(0), Device::Gamepad(1), Device::Gamepad(2)];

#[derive(Clone)]
pub struct TrainingMatch {
    game: Game,
    initial: Game,
    devices: Vec<Device>,
    started: bool,
}

impl TrainingMatch {
    pub fn new(files: Arc<GameFiles>, seed: i32, players: usize) -> Result<Self, String> {
        if !(1..=MAX_PLAYERS).contains(&players) {
            return Err(format!("a training match needs 1 to {MAX_PLAYERS} players"));
        }
        let game = Game::new(files, seed)?;
        Ok(Self { initial: game.clone(), game, devices: DEVICES[..players].to_vec(), started: false })
    }

    pub fn reset(&mut self) {
        self.game = self.initial.clone();
        self.started = false;
    }

    pub fn step(&mut self, inputs: &[Input]) -> Result<(), String> {
        let controls = self.controls(inputs)?;
        let seconds = self.game.files.pack.physics.step_seconds;
        self.advance(Passed { seconds, unscaled_seconds: seconds, realtime_seconds: seconds }, &controls);
        Ok(())
    }

    pub fn frame(&mut self, inputs: &[Input], unscaled_seconds: f32) -> Result<(), String> {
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

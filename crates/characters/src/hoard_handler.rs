use sf_maps::UnityRandom;
use sf_physics::math::{Vec3, vec3};
use sf_stage::{Coroutines, Yield};

use crate::Controller;

pub trait Ground<Unit> {
    fn random(&mut self) -> &mut UnityRandom;
    fn instantiate(&mut self, unit: &Unit, at: Vec3) -> usize;
    fn controller(&mut self, character: usize) -> &mut Controller;
    fn set_collision(&mut self, character: usize, is_on: bool);
    fn wear(&mut self, character: usize, mat: u64);
}

#[derive(Clone, Debug)]
pub struct HoardHandler<Unit> {
    pub unit_waves: Vec<Vec<Unit>>,
    pub character: Unit,
    pub mat: u64,
    pub waves: bool,
    pub wave_units: usize,
    pub specific_number: usize,
    pub spawn: Vec3,
    pub random_spawn: Vec3,
    current_wave: usize,
    characters_alive: Vec<usize>,
    coroutines: Coroutines<std::vec::IntoIter<Unit>>,
}

impl<Unit: Clone> HoardHandler<Unit> {
    pub fn new(character: Unit, mat: u64) -> Self {
        Self {
            unit_waves: vec![],
            character,
            mat,
            waves: true,
            wave_units: 1,
            specific_number: 0,
            spawn: Vec3::ZERO,
            random_spawn: Vec3::ZERO,
            current_wave: 0,
            characters_alive: vec![],
            coroutines: Coroutines::default(),
        }
    }

    pub fn current_wave(&self) -> usize {
        self.current_wave
    }

    pub fn characters_alive(&self) -> &[usize] {
        &self.characters_alive
    }

    pub fn how_many_waves_come(&self) -> usize {
        self.coroutines.how_many_wait()
    }

    pub fn start(&mut self, ground: &mut impl Ground<Unit>) {
        if self.waves {
            self.start_wave(ground);
        }
    }

    pub fn begin_a_frame(&mut self, seconds: f32) {
        self.coroutines.begin_a_frame(seconds);
    }

    pub fn update(&mut self, can_spawn_bots: bool, ground: &mut impl Ground<Unit>) {
        if self.waves && self.characters_alive.is_empty() {
            self.start_wave(ground);
        }
        if self.characters_alive.len() < self.specific_number && can_spawn_bots {
            self.spawn_ai(&self.character.clone(), ground);
        }
    }

    pub fn go_on_after_the_updates(&mut self, ground: &mut impl Ground<Unit>) {
        for units in self.coroutines.due_after_the_updates() {
            self.spawm_enemies(units, ground);
        }
    }

    fn start_wave(&mut self, ground: &mut impl Ground<Unit>) {
        self.spawm_enemies(vec![self.character.clone(); self.wave_units].into_iter(), ground);
        self.current_wave += 1;
    }

    pub fn spawn(&mut self, ground: &mut impl Ground<Unit>) -> Option<()> {
        let units = self.unit_waves.get(self.current_wave)?.clone();
        self.spawm_enemies(units.into_iter(), ground);
        if self.current_wave < self.unit_waves.len() - 1 {
            self.current_wave += 1;
        }
        Some(())
    }

    fn spawm_enemies(&mut self, mut units: std::vec::IntoIter<Unit>, ground: &mut impl Ground<Unit>) {
        const BETWEEN_UNITS: f32 = 0.1;
        if let Some(unit) = units.next() {
            self.spawn_ai(&unit, ground);
            self.coroutines.wait(Yield::WaitForSeconds(BETWEEN_UNITS), units);
        }
    }

    fn spawn_ai(&mut self, unit: &Unit, ground: &mut impl Ground<Unit>) {
        let mut away = |most: f32| ground.random().between(0.0 - most, most);
        let Vec3 { x, y, z } = self.random_spawn;
        let away = vec3(away(x), away(y), away(z));
        let character = ground.instantiate(unit, self.spawn + away);
        ground.controller(character).is_ai = true;
        ground.set_collision(character, true);
        ground.wear(character, self.mat);
        self.characters_alive.push(character);
    }

    pub fn remove_ai(&mut self, character: usize) {
        if let Some(place) = self.characters_alive.iter().position(|alive| *alive == character) {
            self.characters_alive.remove(place);
        }
    }
}

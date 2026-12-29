use sf_maps::Tree;
use sf_physics::math::Vec3;
use sf_stage::{Level, Stage};

use crate::fighter::Brawl;
use crate::levels::MAP;

pub const START: u64 = u64::MAX;

impl Brawl {
    pub fn open_the_start_scene(&mut self, stage: &mut Stage, scene: &Tree) {
        let level = Level::new(stage, scene, self.luck());
        self.levels.insert(START, level);
    }

    pub fn set_the_map_aside(&mut self) -> Option<u64> {
        let map = self.levels.remove(&MAP)?;
        self.levels_spawned += 1;
        self.levels.insert(self.levels_spawned, map);
        Some(self.levels_spawned)
    }

    pub fn unload(&mut self, stage: &mut Stage, level: u64) {
        if let Some(level) = self.levels.remove(&level) {
            level.leave(stage);
        }
    }

    pub fn take_everything_away(&mut self, stage: &mut Stage) {
        let lying: Vec<_> = self.loose.keys().chain(self.empties.keys()).copied().collect();
        for body in lying {
            self.take_away(stage, body);
        }
        for device in self.devices.keys().copied().collect::<Vec<_>>() {
            self.unmake(stage, device);
        }
        self.volleys.clear();
    }

    pub fn lets_them_act(&self) -> bool {
        !self.is_paused && (self.is_fight_on || self.is_in_the_menu)
    }

    /// The game ends a fight inside the hit that decides it, so nothing hurts the winner in the rest of that step.
    pub fn takes_damage(&self) -> bool {
        self.is_in_the_menu || self.is_fight_on && !(self.ends_with_the_last_one && self.is_decided())
    }

    fn is_decided(&self) -> bool {
        let present = || self.fighters.iter().filter(|fighter| !fighter.bodies.is_empty());
        present().any(|fighter| fighter.is_dead) && present().filter(|fighter| !fighter.is_dead).count() <= 1
    }

    pub fn place_of_the_level(&self, level: u64, node: usize) -> Option<Vec3> {
        Some(self.levels.get(&level)?.place_of(node).position)
    }
}

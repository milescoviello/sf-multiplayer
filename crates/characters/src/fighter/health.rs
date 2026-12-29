use sf_physics::Scene;

use super::rig::position;
use super::{Event, Fighter};
use crate::anatomy::{Anatomy, Limb};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HealthOptions {
    pub hp: f32,
    pub regenerates: bool,
}

impl Default for HealthOptions {
    fn default() -> Self {
        Self { hp: 100.0, regenerates: false }
    }
}

impl Fighter {
    pub fn hurt(&mut self, damage: f32, damager: Option<usize>) -> bool {
        const NEW_DAMAGE_AFTER: f32 = 0.2;
        if self.health <= 0.0 || !self.can_die() {
            return false;
        }
        self.damager = damager.or(self.damager);
        self.health -= damage * (100.0 / self.health_options.hp);
        if self.health <= 0.0 && !self.is_moved_elsewhere() {
            self.die();
        }
        if self.since_damage > NEW_DAMAGE_AFTER {
            self.since_damage = 0.0;
        }
        true
    }

    /// Only a reported killing blow kills: the game leaves this much after any smaller one.
    pub fn hurt_from_afar(&mut self, damage: f32) {
        const LEAST: f32 = 1.0;
        if self.can_die() {
            self.health = (self.health - damage).max(LEAST);
        }
    }

    fn can_die(&self) -> bool {
        const SAFE_AFTER_SPAWNING: f32 = 0.5;
        !self.info.is_dead && self.since_spawn >= SAFE_AFTER_SPAWNING
    }

    pub fn kill(&mut self) {
        if self.can_die() {
            self.health = 0.0;
            self.die();
        }
    }

    pub fn start_dead(&mut self) {
        self.health = 0.0;
        self.die();
    }

    pub fn revive(&mut self, anatomy: &Anatomy) {
        const UP_ALREADY: f32 = 2.0;
        (self.health, self.info.is_dead, self.since_spawn, self.info.since_fallen) =
            (anatomy.health, false, 0.0, UP_ALREADY);
        self.damager = None;
    }

    fn die(&mut self) {
        self.info.is_dead = true;
        self.is_disarmed |= self.lays_weapons_down && !self.is_moved_elsewhere();
        self.events.push(Event::Died);
    }

    pub(super) fn pass_the_health(&mut self, anatomy: &Anatomy, scene: &Scene, seconds: f32, can_die: bool) {
        const REGENERATES_PER_SECOND: f32 = 10.0;
        const DEEPEST: f32 = -200.0;
        const WEAKNESS_OF_THE_DEAD: f32 = 0.5;
        self.since_spawn += seconds;
        self.since_damage += seconds;
        self.since_lava += seconds;
        if position(scene, self.body(Limb::Head)).y < DEEPEST && can_die && !self.is_moved_elsewhere() {
            self.kill();
        }
        if self.health_options.regenerates && !self.is_moved_elsewhere() {
            let gained = seconds * REGENERATES_PER_SECOND * (100.0 / self.health_options.hp);
            self.health = (self.health + gained).clamp(0.0, 100.0);
        }
        let lost = (anatomy.health - self.health) / 100.0;
        self.weakness = if self.health > 0.0 { 1.0 + lost } else { WEAKNESS_OF_THE_DEAD };
    }
}

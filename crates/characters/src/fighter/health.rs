use sf_physics::Scene;

use super::rig::position;
use super::{Event, Fighter};
use crate::anatomy::{Anatomy, Limb};

impl Fighter {
    pub fn hurt(&mut self, damage: f32) -> bool {
        const NEW_DAMAGE_AFTER: f32 = 0.2;
        if self.health <= 0.0 || !self.can_die() {
            return false;
        }
        self.health -= damage;
        if self.health <= 0.0 {
            self.die();
        }
        if self.since_damage > NEW_DAMAGE_AFTER {
            self.since_damage = 0.0;
        }
        true
    }

    fn can_die(&self) -> bool {
        const SAFE_AFTER_SPAWNING: f32 = 0.5;
        !self.is_dead && self.since_spawn >= SAFE_AFTER_SPAWNING
    }

    pub fn kill(&mut self) {
        if !self.is_dead {
            self.health = 0.0;
            self.die();
        }
    }

    fn die(&mut self) {
        self.is_dead = true;
        self.events.push(Event::Died);
    }

    pub(super) fn pass_the_health(&mut self, anatomy: &Anatomy, scene: &Scene, seconds: f32) {
        const DEEPEST: f32 = -200.0;
        const WEAKNESS_OF_THE_DEAD: f32 = 0.5;
        self.since_spawn += seconds;
        self.since_damage += seconds;
        if position(scene, self.body(Limb::Head)).y < DEEPEST && self.can_die() {
            self.die();
        }
        let lost = (anatomy.health - self.health) / 100.0;
        self.weakness = if self.health > 0.0 { 1.0 + lost } else { WEAKNESS_OF_THE_DEAD };
    }
}

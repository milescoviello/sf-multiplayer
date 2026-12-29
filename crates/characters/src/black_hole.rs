use std::collections::BTreeSet;

use sf_maps::Part;
use sf_physics::math::Vec3;
use sf_physics::script::{direction, distance};
use sf_physics::{BlastCenter, BodyId, Push};
use sf_stage::{Level, Stage};

use crate::devices::parts;
use crate::fighter::{Brawl, in_a_ball};
use crate::health_handler::{Damage, HealthHandler};

#[derive(Clone, Debug)]
pub struct Hole {
    pub size: f32,
    damager: Option<usize>,
    node: usize,
    known: BTreeSet<BodyId>,
}

impl Hole {
    fn pull(&self, strength: f32, seconds: f32, harder: f32) -> f32 {
        let [size, strength, seconds, harder] = [self.size, strength, seconds, harder].map(f64::from);
        (-strength * seconds * harder + size * -strength * seconds * harder) as f32
    }

    pub(crate) fn of(level: &Level, damager: Option<usize>) -> Option<Self> {
        let node = parts(&level.tree).find(|(_, part)| matches!(part, Part::BlackHole))?.0;
        let mut hole = Self { size: 0.0, damager, node, known: BTreeSet::new() };
        hole.measure(level);
        Some(hole)
    }

    pub(crate) fn measure(&mut self, level: &Level) {
        self.size = level.tree.nodes[self.node].scale[0];
    }
}

impl Brawl {
    pub(crate) fn pull_into_the_holes(&mut self, stage: &mut Stage) {
        let is_old = |id: &&u64| !self.yet_to_begin.contains(id);
        for id in self.devices.keys().filter(is_old).copied().collect::<Vec<_>>() {
            let Some(device) = self.devices.get_mut(&id) else { continue };
            let Some(mut hole) = device.hole.take() else { continue };
            let at = device.root().position;
            if hole.known.is_empty() {
                let camera = self.camera.map(|camera| camera.ball);
                let loose = self.loose.keys().chain(self.empties.keys()).chain(self.device_bodies.keys());
                let of_levels = self.levels.values().flat_map(Level::bodies);
                hole.known = loose.copied().chain(camera).chain(of_levels).collect();
            }
            self.shakes.push(in_a_ball(&mut self.random) * (hole.size * stage.scene.settings.step_seconds * 4.0));
            self.swallow_the_players(stage, &hole, at);
            self.swallow_the_rest(stage, &hole, at);
            if let Some(device) = self.devices.get_mut(&id) {
                device.hole = Some(hole);
            }
        }
    }

    fn swallow_the_players(&mut self, stage: &mut Stage, hole: &Hole, at: Vec3) {
        const DEADLY: f32 = 500.0;
        const STANDS_FAST: f32 = 1.0;
        const KEPT_BY_THE_LOOSE: f32 = 0.8;
        let (size, seconds) = (hole.size, stage.scene.settings.step_seconds);
        let everywhere = BlastCenter { at, radius: 500.0, from_below: 0.0 };
        let near = BlastCenter { at, radius: size * 30.0, from_below: 0.0 };
        for index in 0..self.fighters.len() {
            let held = self.fighters[index].held.iter().flat_map(|held| &held.bodies);
            let bodies: Vec<BodyId> = self.fighters[index].bodies.iter().chain(held).copied().collect();
            let mut is_inside = false;
            for body in bodies {
                let away = (stage.scene.bodies[body].pose().position - at).magnitude();
                if away < size * 3.2 {
                    stage.scene.push_away(body, &everywhere, -1_000_000.0 * seconds, Push::Force);
                }
                is_inside |= away < size * 2.5;
                stage.scene.push_away(body, &near, hole.pull(10_000.0, seconds, 1.0), Push::Force);
                let body = &mut stage.scene.bodies[body];
                if body.drag < STANDS_FAST {
                    body.velocity *= KEPT_BY_THE_LOOSE;
                }
            }
            if is_inside {
                let own = &self.fighters[index];
                if own.health_handler.health > 0.0 && own.controller.has_control {
                    let damage = Damage { damager: hole.damager, ..Damage::by_nobody(DEADLY) };
                    HealthHandler::take_damage(self, stage, index, damage);
                }
            }
        }
    }

    /// The game keeps two lists, and a weapon that already lay there when the hole opened is in both.
    fn swallow_the_rest(&mut self, stage: &mut Stage, hole: &Hole, at: Vec3) {
        const KEPT: f32 = 0.9;
        const PIECES_ARE_PULLED_HARDER: f32 = 5.0;
        let (size, seconds) = (hole.size, stage.scene.settings.step_seconds);
        for body in &hole.known {
            if !stage.scene.is_here(*body) {
                continue;
            }
            let harder = if self.tear_a_piece_off(stage, *body, size, at) { PIECES_ARE_PULLED_HARDER } else { 1.0 };
            let near = BlastCenter { at, radius: size * 30.0 * harder, from_below: 0.0 };
            stage.scene.push_away(*body, &near, hole.pull(500.0, seconds, harder), Push::Acceleration);
            stage.scene.bodies[*body].velocity *= KEPT;
        }
        let near = BlastCenter { at, radius: size * 30.0, from_below: 0.0 };
        for body in self.loose.keys() {
            stage.scene.push_away(*body, &near, hole.pull(500.0, seconds, 1.0), Push::Acceleration);
            stage.scene.bodies[*body].velocity *= KEPT;
        }
    }

    fn tear_a_piece_off(&mut self, stage: &mut Stage, body: BodyId, size: f32, at: Vec3) -> bool {
        let Some((level, node, threshold)) = self.piece_with(body) else { return false };
        let Some(level) = self.levels.get_mut(&level) else { return false };
        if distance(at, level.middle_of(node)) >= size * 4.0 + 1.0 {
            return false;
        }
        if stage.scene.bodies[body].is_kinematic {
            let toward = direction(at - level.place_of(node).position);
            level.strike(stage, node, toward * (threshold + 1.0), 1.0);
        }
        level.switch_colliders(stage, node, false);
        true
    }
}

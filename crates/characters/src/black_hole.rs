use std::cmp::Reverse;

use sf_maps::Part;
use sf_physics::math::Vec3;
use sf_physics::script::{direction, distance, product, sum_of_products};
use sf_physics::{BlastCenter, BodyId, BodyReference, Push, Scene};
use sf_stage::{Level, Stage};

use crate::devices::parts;
use crate::fighter::Brawl;
use crate::health_handler::{Damage, HealthHandler};
use crate::inside_unit_sphere::inside_unit_sphere;
use crate::levels::{MAP, Thing};
use crate::scenes::START;
use crate::snake_ai::SnakeAI;
use crate::steam_stats_and_achievements::EAchievement;

#[derive(Clone, Debug, Default)]
pub struct BlackHole {
    node: usize,
    damager: Option<usize>,
    objects: Vec<BodyReference>,
    spawned_weapons: Option<Vec<BodyReference>>,
    has_started: bool,
}

impl BlackHole {
    pub(crate) fn of(level: &Level, damager: Option<usize>) -> Option<Self> {
        let node = parts(&level.tree).find(|(_, part)| matches!(part, Part::BlackHole))?.0;
        Some(Self { node, damager, objects: vec![], spawned_weapons: None, has_started: false })
    }

    fn start(&mut self, brawl: &Brawl, stage: &Stage) {
        self.has_started = true;
        self.spawned_weapons = stage.side.is_online().then(|| brawl.weapons_everyone_knows(&stage.scene));
        self.objects = brawl.find_rigidbodies(&stage.scene);
    }

    pub(crate) fn on_match_ended(brawl: &mut Brawl, players_alive: &[usize]) {
        if players_alive.iter().any(|player| brawl.fighters[*player].controller.has_control) {
            brawl.steam_stats.unlock_achievement(EAchievement::Blackhole);
        }
    }

    fn fixed_update(&mut self, brawl: &mut Brawl, stage: &mut Stage, (at, x): (Vec3, f32)) {
        let seconds = stage.scene.settings.step_seconds;
        brawl.shakes.push(inside_unit_sphere(&mut stage.random) * x * seconds * 4.0);
        brawl.shake_the_camera(&mut stage.scene);
        for player in 0..brawl.fighters.len() {
            self.pull_a_player(brawl, stage, (player, at, x));
        }
        for body in self.objects.iter().filter_map(|own| stage.scene.referred(*own)).collect::<Vec<_>>() {
            let harder = if brawl.tear_a_piece_off(stage, body, (at, x)) { 5.0 } else { 1.0 };
            pull(&mut stage.scene, body, (at, x), harder);
        }
        let weapons = self.spawned_weapons.as_ref().unwrap_or(&brawl.spawned_weapons);
        for body in weapons.iter().filter_map(|own| stage.scene.referred(*own)).collect::<Vec<_>>() {
            pull(&mut stage.scene, body, (at, x), 1.0);
        }
    }

    fn pull_a_player(&self, brawl: &mut Brawl, stage: &mut Stage, (player, at, x): (usize, Vec3, f32)) {
        const DEADLY: f32 = 500.0;
        const KEPT: f32 = 0.8;
        let seconds = stage.scene.settings.step_seconds;
        let everywhere = BlastCenter { at, radius: 500.0, from_below: 0.0 };
        let near = BlastCenter { at, radius: x * 30.0, from_below: 0.0 };
        let held = brawl.fighters[player].held.iter().flat_map(|held| &held.bodies);
        let bodies: Vec<BodyId> = brawl.fighters[player].bodies.iter().chain(held).copied().collect();
        let mut is_inside = false;
        for body in bodies {
            let away = f64::from(distance(at, stage.scene.place_of_the_object(body).position));
            if away < product([x, 3.2]) {
                stage.scene.push_away(body, &everywhere, -1_000_000.0 * seconds, Push::Force);
            }
            is_inside |= away < product([x, 2.5]);
            let force = sum_of_products([&[-10_000.0, seconds], &[x, -10_000.0, seconds]]);
            stage.scene.push_away(body, &near, force, Push::Force);
            if stage.scene.bodies[body].drag < 1.0 {
                stage.scene.slow_down(body, KEPT);
            }
        }
        let own = &brawl.fighters[player];
        if is_inside && own.health_handler.health > 0.0 && own.controller.has_control {
            let damage = Damage { damager: self.damager, ..Damage::by_nobody(DEADLY) };
            HealthHandler::take_damage(brawl, stage, player, damage);
        }
    }

    fn add_run_time_weapon(&mut self, of_the_manager: &mut Vec<BodyReference>, new_weapon: BodyReference) {
        let spawned_weapons = self.spawned_weapons.as_mut().unwrap_or(of_the_manager);
        if !spawned_weapons.contains(&new_weapon) {
            spawned_weapons.push(new_weapon);
        }
    }
}

fn pull(scene: &mut Scene, body: BodyId, (at, x): (Vec3, f32), harder: f32) {
    const KEPT: f32 = 0.9;
    let seconds = scene.settings.step_seconds;
    let near = BlastCenter { at, radius: product([x, 30.0, harder]) as f32, from_below: 0.0 };
    let force = sum_of_products([&[-500.0, seconds, harder], &[x, -500.0, seconds, harder]]);
    scene.push_away(body, &near, force, Push::Acceleration);
    scene.slow_down(body, KEPT);
}

impl Brawl {
    pub(crate) fn update_the_black_holes(&mut self, stage: &mut Stage) {
        let is_old = |id: &&u64| !self.yet_to_begin.contains(&Thing::Device(**id));
        for id in self.devices.keys().filter(is_old).copied().collect::<Vec<_>>() {
            let Some(device) = self.devices.get_mut(&id) else { continue };
            let Some(mut hole) = device.black_hole.take() else { continue };
            let place = (device.root().position, device.level.tree.nodes[hole.node].scale[0]);
            if !hole.has_started {
                hole.start(self, stage);
            }
            hole.fixed_update(self, stage, place);
            if let Some(device) = self.devices.get_mut(&id) {
                device.black_hole = Some(hole);
            }
        }
    }

    pub fn on_match_ended(&mut self, players_alive: &[usize]) {
        for id in self.devices.keys().copied().collect::<Vec<_>>() {
            let Some(device) = self.devices.get_mut(&id) else { continue };
            if device.black_hole.take().is_some_and(|hole| hole.has_started) {
                BlackHole::on_match_ended(self, players_alive);
            }
            if !self.yet_to_begin.contains(&Thing::Device(id)) {
                SnakeAI::on_match_ended(self, id);
            }
        }
    }

    pub(crate) fn insert_into_black_hole(&mut self, scene: &Scene, weapon: BodyId) {
        let weapon = scene.reference_to(weapon);
        for hole in self.devices.values_mut().filter_map(|device| device.black_hole.as_mut()) {
            hole.add_run_time_weapon(&mut self.spawned_weapons, weapon);
        }
    }

    fn weapons_everyone_knows(&self, scene: &Scene) -> Vec<BodyReference> {
        let map = self
            .levels
            .get(&MAP)
            .into_iter()
            .flat_map(|map| map.bodies_in_the_order_of_the_file(Part::is_ground_weapon));
        map.chain(self.loose.keys().copied()).map(|body| scene.reference_to(body)).collect()
    }

    /// Unity hands a script the objects in the order of their numbers. What is made while the game runs has negative ones,
    /// the latest the lowest, and those of a scene follow its file.
    fn find_rigidbodies(&self, scene: &Scene) -> Vec<BodyReference> {
        let is_of_a_scene = |level: &u64| [START, MAP].contains(level);
        let spawned = self.levels.iter().filter(|(id, _)| !is_of_a_scene(id)).flat_map(|(_, level)| level.bodies());
        let loose = self.loose.values().flat_map(|own| own.bodies().map(|(_, body)| body));
        let empties = self.empties.values().flat_map(|own| own.bodies().map(|(_, body)| body));
        let devices = self.device_bodies.keys().copied();
        let mut found: Vec<BodyId> = loose.chain(empties).chain(devices).chain(spawned).collect();
        found.sort_unstable_by_key(|body| Reverse(scene.made_as(*body)));
        found.extend(self.camera.map(|camera| camera.ball));
        let scenes = [START, MAP].into_iter().filter_map(|id| self.levels.get(&id));
        found.extend(
            scenes.flat_map(|scene| scene.bodies_in_the_order_of_the_file(|part| matches!(part, Part::Body(_)))),
        );
        found.into_iter().map(|body| scene.reference_to(body)).collect()
    }

    fn tear_a_piece_off(&mut self, stage: &mut Stage, body: BodyId, (at, x): (Vec3, f32)) -> bool {
        let Some((level, node, force_threshold)) = self.piece_with(body) else { return false };
        let Some(level) = self.levels.get_mut(&level) else { return false };
        if f64::from(distance(at, level.middle_of(node))) >= product([x, 4.0]) + 1.0 {
            return false;
        }
        if stage.scene.bodies[body].is_kinematic {
            let toward = direction(at - level.place_of(node).position);
            level.strike(stage, node, toward * (force_threshold + 1.0), 1.0);
        }
        level.switch_colliders(stage, node, false);
        true
    }
}

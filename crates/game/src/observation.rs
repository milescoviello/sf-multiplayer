use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use sf_characters::{Brawl, BulletState, Limb};
use sf_maps::Hazard;
use sf_physics::math::{Vec3, vec3};
use sf_physics::{Cast, Scene, Shape};

use crate::controller_handler::Controller;
use crate::game::Game;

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

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct GroundObservation {
    distance: f32,
    lava: bool,
    deadly: bool,
    position: [f32; 3],
}

#[derive(Clone)]
pub(crate) struct GroundCache {
    players: Vec<[GroundObservation; OBSERVATION_GROUND_RAYS]>,
    positions: Vec<Vec3>,
    valid: Vec<bool>,
    excluded: Vec<bool>,
    excluded_signature: u64,
    scene_revision: u64,
    hazard_signature: u64,
    controller_signature: u64,
    casts: Vec<Cast>,
    cast_owners: Vec<usize>,
    stale: bool,
}

impl GroundCache {
    pub(crate) fn new() -> Self {
        Self {
            players: Vec::new(),
            positions: Vec::new(),
            valid: Vec::new(),
            excluded: Vec::new(),
            excluded_signature: 0,
            scene_revision: 0,
            hazard_signature: 0,
            controller_signature: 0,
            casts: Vec::new(),
            cast_owners: Vec::new(),
            stale: true,
        }
    }

    pub(crate) fn invalidate(&mut self) {
        self.stale = true;
    }

    pub(crate) fn players(&self) -> &[[GroundObservation; OBSERVATION_GROUND_RAYS]] {
        &self.players
    }

    pub(crate) fn ensure(&mut self, game: &mut Game) {
        let player_count = game.controller_handler.players.len();
        if !self.stale
            && self.players.len() == player_count
            && self.positions.len() == player_count
            && self.valid.len() == player_count
        {
            return;
        }
        self.update(game);
        self.stale = false;
    }

    fn update(&mut self, game: &mut Game) {
        let game = &mut *game;
        let scene = &mut game.stage.scene;
        let brawl = &game.brawl;
        let controllers = &game.controller_handler.players;
        let GroundCache {
            players,
            positions,
            valid,
            excluded,
            excluded_signature,
            scene_revision,
            hazard_signature,
            controller_signature,
            casts,
            cast_owners,
            ..
        } = self;
        let next_excluded_signature = compute_exclusion_signature(brawl);
        let next_controller_signature = compute_controller_signature(controllers);
        if excluded.len() != scene.bodies.len() || *excluded_signature != next_excluded_signature {
            excluded.clear();
            excluded.resize(scene.bodies.len(), false);
            for (body, excluded) in excluded.iter_mut().enumerate() {
                *excluded = brawl.loose.contains_key(&body)
                    || brawl.fighters.iter().any(|fighter| fighter.bodies.contains(&body) || fighter.holds_body(body));
            }
            *excluded_signature = next_excluded_signature;
            valid.fill(false);
        }
        if *controller_signature != next_controller_signature {
            *controller_signature = next_controller_signature;
            valid.fill(false);
        }
        let next_scene_revision = scene.geometry_revision();
        if *scene_revision != next_scene_revision {
            *scene_revision = next_scene_revision;
            valid.fill(false);
        }
        let next_hazard_signature = compute_hazard_signature(brawl);
        if *hazard_signature != next_hazard_signature {
            *hazard_signature = next_hazard_signature;
            valid.fill(false);
        }
        players.resize_with(controllers.len(), || std::array::from_fn(|_| GroundObservation::default()));
        positions.resize(controllers.len(), Vec3::ZERO);
        valid.resize(controllers.len(), false);
        casts.clear();
        cast_owners.clear();
        for (player_index, player) in controllers.iter().enumerate() {
            let fighter = &brawl.fighters[player.fighter];
            let hip = fighter.bodies[Limb::Hip as usize];
            let hip_position = scene.bodies[hip].center_to_world.position;
            if valid[player_index] && positions[player_index] == hip_position {
                continue;
            }
            positions[player_index] = hip_position;
            valid[player_index] = true;
            for ray in 0..OBSERVATION_GROUND_RAYS {
                let angle = ray as f32 * std::f32::consts::TAU / OBSERVATION_GROUND_RAYS as f32;
                let along = vec3(0.0, angle.cos(), angle.sin());
                casts.push(Cast { from: hip_position, along, reach: GROUND_RAY_REACH, radius: 0.0 });
                cast_owners.push(player_index);
            }
        }
        scene.nearest_many(
            casts.as_slice(),
            |shape| include_shape(excluded, shape),
            |index, hit| {
                let player = cast_owners[index];
                let ray = index % OBSERVATION_GROUND_RAYS;
                let cast = casts[index];
                let (distance, point, lava, deadly) = match hit {
                    Some((shape, hit)) => {
                        let hazard = brawl.hazards.get(&shape);
                        (
                            hit.distance,
                            hit.point,
                            matches!(hazard, Some(Hazard::Lava)),
                            matches!(hazard, Some(Hazard::Kill | Hazard::Edge)),
                        )
                    }
                    None => (cast.reach, cast.from + cast.along * cast.reach, false, false),
                };
                players[player][ray] = GroundObservation { distance, lava, deadly, position: point.to_array() };
            },
        );
    }
}

fn compute_exclusion_signature(brawl: &Brawl) -> u64 {
    let mut hasher = DefaultHasher::new();
    brawl.fighters.len().hash(&mut hasher);
    for fighter in &brawl.fighters {
        fighter.bodies.hash(&mut hasher);
        fighter.info.is_dead.hash(&mut hasher);
        if let Some(held) = &fighter.held {
            true.hash(&mut hasher);
            held.weapon.hash(&mut hasher);
            held.bodies.hash(&mut hasher);
        } else {
            false.hash(&mut hasher);
        }
    }
    brawl.loose.len().hash(&mut hasher);
    for (body, loose) in &brawl.loose {
        body.hash(&mut hasher);
        loose.weapon.hash(&mut hasher);
    }
    hasher.finish()
}

fn compute_controller_signature(controllers: &[Controller]) -> u64 {
    let mut hasher = DefaultHasher::new();
    controllers.len().hash(&mut hasher);
    for controller in controllers {
        controller.player_id.hash(&mut hasher);
        controller.fighter.hash(&mut hasher);
    }
    hasher.finish()
}

fn compute_hazard_signature(brawl: &Brawl) -> u64 {
    let mut hasher = DefaultHasher::new();
    brawl.hazards.len().hash(&mut hasher);
    for (shape, hazard) in &brawl.hazards {
        shape.hash(&mut hasher);
        hazard_kind(*hazard).hash(&mut hasher);
    }
    hasher.finish()
}

fn hazard_kind(hazard: Hazard) -> u8 {
    match hazard {
        Hazard::Lava => 1,
        Hazard::Kill => 2,
        Hazard::Edge => 3,
    }
}

fn include_shape(excluded: &[bool], shape: &Shape) -> bool {
    shape.body.is_none_or(|body| !excluded.get(body).copied().unwrap_or(true))
}

struct BufferWriter<'a> {
    output: &'a mut [f32],
    at: usize,
}

impl<'a> BufferWriter<'a> {
    fn new(output: &'a mut [f32]) -> Result<Self, String> {
        if output.len() != OBSERVATION_FLOATS {
            return Err(format!("observation buffer needs {OBSERVATION_FLOATS} floats, got {}", output.len()));
        }
        Ok(Self { output, at: 0 })
    }

    fn put(&mut self, value: f32) {
        self.output[self.at] = value;
        self.at += 1;
    }

    fn put_zeros(&mut self, count: usize) {
        for _ in 0..count {
            self.put(0.0);
        }
    }

    fn put_array<const N: usize>(&mut self, values: [f32; N]) {
        for value in values {
            self.put(value);
        }
    }

    fn put_absent_player(&mut self) {
        self.put(-1.0);
        self.put_zeros(OBSERVATION_FLOATS_PER_PLAYER - 1);
    }

    fn put_player_direct(
        &mut self,
        scene: &Scene,
        brawl: &Brawl,
        controllers: &[Controller],
        player_index: usize,
        observer_position: Vec3,
        cache: &[[GroundObservation; OBSERVATION_GROUND_RAYS]],
    ) {
        let player = &controllers[player_index];
        let fighter = &brawl.fighters[player.fighter];
        let hip = fighter.bodies[Limb::Hip as usize];
        let hip_position = scene.bodies[hip].center_to_world.position;
        self.put(player.player_id as f32);
        self.put(fighter.health_handler.health);
        self.put_array((hip_position - observer_position).to_array());
        self.put_array(scene.bodies[hip].velocity.to_array());
        for limb in Limb::ALL {
            let body = fighter.bodies[limb as usize];
            self.put_array((scene.bodies[body].center_to_world.position - hip_position).to_array());
        }
        self.put_array(fighter.aim.forward.to_array());
        self.put(fighter.info.is_dead as u8 as f32);
        self.put(fighter.info.is_grounded as u8 as f32);
        self.put(fighter.info.since_grounded);
        self.put(fighter.info.since_fallen);
        self.put(fighter.info.since_wall);
        self.put(fighter.block_handler.is_blocking as u8 as f32);
        self.put(fighter.block_handler.block_force);
        self.put(fighter.fighting.counter);
        if let Some(held) = &fighter.held {
            self.put(1.0);
            self.put(held.weapon as f32);
            self.put(held.bullets_left() as f32);
        } else {
            self.put(0.0);
            self.put(-1.0);
            self.put(0.0);
        }
        for ground in &cache[player_index] {
            self.put(ground.distance);
            self.put(ground.lava as u8 as f32);
            self.put(ground.deadly as u8 as f32);
            self.put_array((Vec3::from_array(ground.position) - observer_position).to_array());
        }
    }

    fn put_projectile_parts(&mut self, position: [f32; 3], velocity: [f32; 3], shooter: Option<usize>) {
        self.put_array(position);
        self.put_array(velocity);
        self.put(shooter.is_some() as u8 as f32);
        self.put(shooter.map_or(0.0, |shooter| shooter as f32));
    }

    fn put_loose_parts(&mut self, weapon: usize, position: [f32; 3], velocity: [f32; 3]) {
        self.put_array(position);
        self.put_array(velocity);
        self.put(weapon as f32);
    }

    fn finish(self) {
        debug_assert_eq!(self.at, OBSERVATION_FLOATS);
    }
}

pub(crate) fn write_observation(
    game: &mut Game,
    observer: usize,
    cache: &[[GroundObservation; OBSERVATION_GROUND_RAYS]],
    output: &mut [f32],
) -> Result<(), String> {
    let game = &mut *game;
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
    let mut writer = BufferWriter::new(output)?;
    writer.put(game.manager.last_map_number as f32);
    writer.put(controllers.len() as f32);
    writer.put(
        brawl
            .volleys
            .iter()
            .map(|volley| volley.bullets.iter().filter(|bullet| bullet.state != BulletState::Gone).count())
            .sum::<usize>() as f32,
    );
    writer.put(brawl.loose.len() as f32);
    for index in 0..OBSERVATION_PLAYERS {
        if index < controllers.len() {
            writer.put_player_direct(scene, brawl, controllers, index, observer_position, cache);
        } else {
            writer.put_absent_player();
        }
    }
    let mut written = 0;
    for volley in &brawl.volleys {
        for bullet in &volley.bullets {
            if bullet.state == BulletState::Gone {
                continue;
            }
            if written < OBSERVATION_PROJECTILES {
                writer.put_projectile_parts(
                    (bullet.at - observer_position).to_array(),
                    bullet.velocity().to_array(),
                    volley.shooter,
                );
                written += 1;
            }
        }
    }
    for _ in written..OBSERVATION_PROJECTILES {
        writer.put_zeros(8);
    }
    written = 0;
    for (body, loose) in &brawl.loose {
        if written < OBSERVATION_LOOSE_WEAPONS {
            let body = &scene.bodies[*body];
            writer.put_loose_parts(
                loose.weapon,
                (body.center_to_world.position - observer_position).to_array(),
                body.velocity.to_array(),
            );
            written += 1;
        }
    }
    for _ in written..OBSERVATION_LOOSE_WEAPONS {
        writer.put_zeros(7);
    }
    writer.finish();
    Ok(())
}

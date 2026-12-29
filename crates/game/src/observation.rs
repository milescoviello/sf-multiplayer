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
    pub fn new(observer: usize, map: u32) -> Self {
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
        let mut writer = BufferWriter::new(output)?;
        writer.put(self.map as f32);
        writer.put(self.player_count as f32);
        writer.put(self.projectile_count as f32);
        writer.put(self.loose_count as f32);
        for player in self.players.iter().take(OBSERVATION_PLAYERS) {
            if let Some(player) = player {
                writer.put_player(player);
            } else {
                writer.put_absent_player();
            }
        }
        for projectile in self.projectiles.iter().take(OBSERVATION_PROJECTILES) {
            writer.put_projectile(*projectile);
        }
        for loose in self.loose_weapons.iter().take(OBSERVATION_LOOSE_WEAPONS) {
            writer.put_loose(*loose);
        }
        writer.finish();
        Ok(())
    }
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

    fn put_array<const N: usize>(&mut self, values: [f32; N]) {
        for value in values {
            self.put(value);
        }
    }

    fn put_absent_player(&mut self) {
        self.put(-1.0);
        for _ in 1..OBSERVATION_FLOATS_PER_PLAYER {
            self.put(0.0);
        }
    }

    fn put_player(&mut self, player: &PlayerObservation) {
        self.put(player.slot as f32);
        self.put(player.health);
        self.put_array(player.position);
        self.put_array(player.velocity);
        for limb in player.limbs {
            self.put_array(limb);
        }
        self.put_array(player.aim);
        self.put(player.is_dead as u8 as f32);
        self.put(player.is_grounded as u8 as f32);
        self.put(player.since_grounded);
        self.put(player.since_fallen);
        self.put(player.since_wall);
        self.put(player.is_blocking as u8 as f32);
        self.put(player.block_force);
        self.put(player.fighting_counter);
        if let Some(held) = player.held_weapon {
            self.put(1.0);
            self.put(held.weapon as f32);
            self.put(held.bullets_left as f32);
        } else {
            self.put(0.0);
            self.put(-1.0);
            self.put(0.0);
        }
        for ground in player.ground {
            self.put(ground.distance);
            self.put(ground.lava as u8 as f32);
            self.put(ground.deadly as u8 as f32);
            self.put_array(ground.position);
        }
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

    fn put_projectile(&mut self, projectile: Option<ProjectileObservation>) {
        if let Some(projectile) = projectile {
            self.put_projectile_parts(projectile.position, projectile.velocity, projectile.shooter);
        } else {
            for _ in 0..8 {
                self.put(0.0);
            }
        }
    }

    fn put_loose_parts(&mut self, weapon: usize, position: [f32; 3], velocity: [f32; 3]) {
        self.put_array(position);
        self.put_array(velocity);
        self.put(weapon as f32);
    }

    fn put_loose(&mut self, loose: Option<LooseObservation>) {
        if let Some(loose) = loose {
            self.put_loose_parts(loose.weapon, loose.position, loose.velocity);
        } else {
            for _ in 0..7 {
                self.put(0.0);
            }
        }
    }

    fn finish(self) {
        debug_assert_eq!(self.at, OBSERVATION_FLOATS);
    }
}

pub(crate) fn cache_ground_rays(
    game: &mut Game,
    cache: &mut Vec<[GroundObservation; OBSERVATION_GROUND_RAYS]>,
    casts: &mut Vec<Cast>,
) {
    let game = &mut *game;
    let scene = &mut game.stage.scene;
    let brawl = &game.brawl;
    let controllers = &game.controller_handler.players;
    casts.clear();
    for player in controllers.iter() {
        let fighter = &brawl.fighters[player.fighter];
        let hip = fighter.bodies[Limb::Hip as usize];
        let hip_position = scene.bodies[hip].center_to_world.position;
        for ray in 0..OBSERVATION_GROUND_RAYS {
            let angle = ray as f32 * std::f32::consts::TAU / OBSERVATION_GROUND_RAYS as f32;
            let along = vec3(0.0, angle.cos(), angle.sin());
            casts.push(Cast { from: hip_position, along, reach: GROUND_RAY_REACH, radius: 0.0 });
        }
    }
    cache.clear();
    cache.extend((0..controllers.len()).map(|_| std::array::from_fn(|_| GroundObservation::default())));
    scene.nearest_many(
        casts.as_slice(),
        |shape| include_shape(brawl, shape),
        |index, hit| {
            let player = index / OBSERVATION_GROUND_RAYS;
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
            cache[player][ray] = GroundObservation { distance, lava, deadly, position: point.to_array() };
        },
    );
}

fn include_shape(brawl: &Brawl, shape: &Shape) -> bool {
    let Some(body) = shape.body else { return true };
    !brawl.fighters.iter().any(|fighter| fighter.bodies.contains(&body))
        && !brawl.fighters.iter().any(|fighter| fighter.holds_body(body))
        && !brawl.loose.contains_key(&body)
}

pub(crate) fn observe(
    game: &mut Game,
    observer: usize,
    cache: &[[GroundObservation; OBSERVATION_GROUND_RAYS]],
) -> Result<Observation, String> {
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
        for (ray, ground) in own.ground.iter_mut().enumerate() {
            let cached = cache[index][ray];
            *ground = GroundObservation {
                position: (Vec3::from_array(cached.position) - observer_position).to_array(),
                ..cached
            };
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
        writer.put_projectile(None);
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
        writer.put_loose(None);
    }
    writer.finish();
    Ok(())
}

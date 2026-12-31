use sf_maps::UnityRandom;
use sf_physics::math::Vec3;
use sf_physics::script::{distance, product};
use sf_physics::unity::{Local, Object};

use super::check_dynamic_collision::CheckDynamicCollision;
use super::chunk::{Collider, CollisionInfo, FracturedChunk, Renderer};
use crate::text_examples::matrix::Matrix;
use crate::ultimate_fracturing::engine::{Bounds, Vec4, approximately};
use crate::ultimate_fracturing::fracture_settings::FractureSettings;
use crate::ultimate_fracturing::support_plane::SupportPlane;
use crate::ultimate_fracturing::vertex_data::Mesh;

const DESTROYED: &str = "the chunk is still there";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EFracturePattern {
    Bsp,
    Voronoi,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ECCAlgorithm {
    Fast,
    Normal,
    Legacy,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PrefabInfo {
    pub min_life_time: f32,
    pub max_life_time: f32,
    pub game_object: usize,
}

impl PrefabInfo {
    pub fn of(game_object: usize) -> Self {
        Self { min_life_time: f32::INFINITY, max_life_time: f32::INFINITY, game_object }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AudioClip {
    pub clip: usize,
    pub seconds: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    pub game_object: usize,
    pub method: String,
}

#[derive(Clone, Debug)]
pub struct FractureEvents {
    pub detach_min_mass: f32,
    pub detach_min_velocity: f32,
    pub detach_exit_force: f32,
    pub detach_upwards_modifier: f32,
    pub detach_sound: Option<usize>,
    pub detach_prefabs: Vec<PrefabInfo>,
    pub detach_collision_call: Option<Call>,
    pub detached_life_time: [f32; 2],
    pub detached_offscreen_life_time: f32,
    pub detached_min_mass: f32,
    pub detached_min_velocity: f32,
    pub detached_max_sounds: usize,
    pub detached_sounds: Vec<AudioClip>,
    pub detached_max_prefabs: usize,
    pub detached_prefabs: Vec<PrefabInfo>,
    pub detached_collision_call: Option<Call>,
    pub explosion_sound: Option<usize>,
    pub explosion_prefabs_instance_count: usize,
    pub explosion_prefabs: Vec<PrefabInfo>,
    pub impact_sound: Option<usize>,
    pub impact_prefabs: Vec<PrefabInfo>,
    pub detached_any_call: Option<Call>,
}

impl Default for FractureEvents {
    fn default() -> Self {
        Self {
            detach_min_mass: 1.0,
            detach_min_velocity: 1.0,
            detach_exit_force: 0.0,
            detach_upwards_modifier: 0.0,
            detach_sound: None,
            detach_prefabs: vec![],
            detach_collision_call: None,
            detached_life_time: [f32::INFINITY; 2],
            detached_offscreen_life_time: f32::INFINITY,
            detached_min_mass: 1.0,
            detached_min_velocity: 1.0,
            detached_max_sounds: 5,
            detached_sounds: vec![],
            detached_max_prefabs: 5,
            detached_prefabs: vec![],
            detached_collision_call: None,
            explosion_sound: None,
            explosion_prefabs_instance_count: 10,
            explosion_prefabs: vec![],
            impact_sound: None,
            impact_prefabs: vec![],
            detached_any_call: None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Happening {
    Sound { clip: usize, at: Vec3 },
    Prefab { game_object: usize, at: Vec3, seconds_to_die: Option<f32> },
    ExplosionForce { chunk: usize, force: f32, at: Vec3, radius: f32, upwards_modifier: f32 },
}

pub trait Surroundings {
    fn random(&mut self) -> &mut UnityRandom;
    fn happens(&mut self, what: Happening);
    fn log(&mut self, message: &str);
    fn send_message(&mut self, call: &Call, collision: Option<&mut CollisionInfo>);
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Blast {
    pub position: Vec3,
    pub force: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlastWithin {
    pub blast: Blast,
    pub radius: f32,
    pub plays_sound: bool,
    pub instances_prefabs: bool,
    pub also_explodes_free: bool,
    pub checks_structure_integrity_after: bool,
}

#[derive(Clone, Debug)]
pub struct SingleMesh {
    pub name: String,
    pub mesh: Mesh,
    pub local: Local,
    pub renderer: Renderer,
}

#[derive(Clone, Debug)]
pub struct FracturedObject {
    pub name: String,
    pub object: Object,
    pub layer: i32,
    pub source_layer: Option<i32>,
    pub settings: FractureSettings,
    pub events: FractureEvents,
    pub start_static: bool,
    pub renderer: Option<Renderer>,
    pub split_sub_mesh_index: Option<i32>,
    pub collider: Option<Collider>,
    pub is_kinematic: Option<bool>,
    pub support_planes: Vec<SupportPlane>,
    pub chunks: Vec<Option<FracturedChunk>>,
    pub single_mesh_object: Option<SingleMesh>,
    pub is_using_single_mesh_object_draw: bool,
    pub decompose_radius: f32,
    pub(super) checks_detached: bool,
    is_exploded: bool,
    is_detached: bool,
    gizmos_material: Option<String>,
    free_chunk_sound_timers: Vec<f32>,
    free_chunk_prefab_timers: Vec<f32>,
}

impl FracturedObject {
    pub const GIZMO_COLOR_SUPPORT: Vec4 = [0.0, 0.0, 0.2, 0.7];
    pub const GIZMO_COLOR_NON_SUPPORT: Vec4 = [0.3, 0.0, 0.0, 0.7];

    pub fn new(name: String, object: Object) -> Self {
        Self {
            name,
            object,
            layer: 0,
            source_layer: None,
            settings: FractureSettings::default(),
            events: FractureEvents::default(),
            start_static: false,
            renderer: None,
            split_sub_mesh_index: None,
            collider: None,
            is_kinematic: None,
            support_planes: vec![],
            chunks: vec![],
            single_mesh_object: None,
            is_using_single_mesh_object_draw: false,
            decompose_radius: 1.0,
            checks_detached: false,
            is_exploded: false,
            is_detached: false,
            gizmos_material: None,
            free_chunk_sound_timers: vec![],
            free_chunk_prefab_timers: vec![],
        }
    }

    pub fn gizmos_material(&mut self) -> &str {
        const SHADER: &str = "Unlit/FracturingColored";
        self.gizmos_material.get_or_insert_with(|| SHADER.into())
    }

    pub fn set_gizmos_material(&mut self, material: Option<String>) {
        self.gizmos_material = material;
    }

    pub fn chunk(&self, chunk: usize) -> &FracturedChunk {
        self.chunks[chunk].as_ref().expect(DESTROYED)
    }

    pub fn chunk_mut(&mut self, chunk: usize) -> &mut FracturedChunk {
        self.chunks[chunk].as_mut().expect(DESTROYED)
    }

    pub fn is_destructible_chunk(&self, chunk: usize) -> bool {
        self.chunk(chunk).is_destructible_chunk(Some(self.settings.support_chunks_are_indestructible))
    }

    pub fn start(&mut self, around: &mut impl Surroundings) -> Option<CheckDynamicCollision> {
        (self.checks_detached, self.is_exploded, self.is_detached) = (false, false, false);
        self.set_single_mesh_visibility(true);
        let is_dynamic = self.is_kinematic == Some(false);
        if !self.start_static && !is_dynamic {
            self.check_detach_non_supported_chunks(true, around);
        }
        self.begin_the_timers();
        (!self.start_static && is_dynamic).then_some(CheckDynamicCollision)
    }

    fn begin_the_timers(&mut self) {
        self.free_chunk_sound_timers = vec![0.0; self.events.detached_max_sounds];
        self.free_chunk_prefab_timers = vec![0.0; self.events.detached_max_prefabs];
    }

    pub fn update(&mut self, delta_time: f32, around: &mut impl Surroundings) {
        if self.checks_detached {
            self.check_detach_non_supported_chunks(true, around);
            self.checks_detached = false;
        }
        self.free_chunk_sound_timers.resize(self.events.detached_max_sounds, 0.0);
        self.free_chunk_prefab_timers.resize(self.events.detached_max_prefabs, 0.0);
        for timer in self.free_chunk_sound_timers.iter_mut().chain(&mut self.free_chunk_prefab_timers) {
            if *timer >= 0.0 {
                *timer -= delta_time;
            }
        }
    }

    pub fn on_create_fractured_object(&mut self, around: &mut impl Surroundings) {
        (self.checks_detached, self.is_exploded, self.is_detached) = (false, false, false);
        self.is_using_single_mesh_object_draw = true;
        if !self.start_static {
            self.check_detach_non_supported_chunks(true, around);
        }
        self.begin_the_timers();
    }

    pub fn set_single_mesh_visibility(&mut self, is_enabled: bool) {
        let Some(single) = &mut self.single_mesh_object else { return };
        if self.is_using_single_mesh_object_draw == is_enabled {
            return;
        }
        single.renderer.is_enabled = is_enabled;
        for chunk in self.chunks.iter_mut().flatten() {
            chunk.renderer.is_enabled = !is_enabled;
        }
        self.is_using_single_mesh_object_draw = is_enabled;
    }

    pub fn reset_chunks(&mut self, around: &mut impl Surroundings) -> bool {
        if self.chunks.iter().any(Option::is_none) {
            return false;
        }
        for chunk in self.chunks.iter_mut().flatten() {
            chunk.reset_chunk();
        }
        if !self.start_static {
            self.check_detach_non_supported_chunks(true, around);
        }
        self.set_single_mesh_visibility(true);
        (self.is_detached, self.is_exploded) = (false, false);
        true
    }

    pub(super) fn still_there(&self) -> Vec<usize> {
        (0..self.chunks.len()).filter(|chunk| self.chunks[*chunk].is_some()).collect()
    }

    pub fn get_destructible_chunks_in_radius(
        &self,
        position: Vec3,
        radius: f32,
        also_include_free: bool,
    ) -> Vec<usize> {
        let is_reached = |place: &usize| {
            let chunk = self.chunk(*place);
            (also_include_free || !chunk.is_detached_chunk)
                && self.is_destructible_chunk(*place)
                && distance(self.position_of(chunk), position) < radius
        };
        self.still_there().into_iter().filter(is_reached).collect()
    }

    pub fn explode(&mut self, Blast { position, force }: Blast, around: &mut impl Surroundings) {
        if self.is_exploded {
            return;
        }
        if let Some(clip) = self.events.explosion_sound {
            around.happens(Happening::Sound { clip, at: position });
        }
        if !self.events.explosion_prefabs.is_empty() && !self.chunks.is_empty() {
            for _ in 0..self.events.explosion_prefabs_instance_count {
                let info = drawn(&self.events.explosion_prefabs, around);
                let count = self.chunks.len() as i32;
                let chunk = loop {
                    if let Some(chunk) = &self.chunks[around.random().range(0, count) as usize] {
                        break chunk;
                    }
                };
                instantiate(info, self.position_of(chunk), around);
            }
        }
        self.explode_chunks(Blast { position, force }, 0.0, around);
        self.is_exploded = true;
    }

    pub fn explode_within(&mut self, within: BlastWithin, around: &mut impl Surroundings) {
        let Blast { position, force } = within.blast;
        if let Some(clip) = self.events.explosion_sound.filter(|_| within.plays_sound) {
            around.happens(Happening::Sound { clip, at: position });
        }
        let reached = self.get_destructible_chunks_in_radius(position, within.radius, within.also_explodes_free);
        for chunk in &reached {
            self.detach_from_object(*chunk, false, around);
            around.happens(explosion_force(*chunk, force, position, 0.0));
        }
        let count = self.events.explosion_prefabs_instance_count;
        if within.instances_prefabs && !self.events.explosion_prefabs.is_empty() && count > 0 && !reached.is_empty() {
            for _ in 0..count.max(reached.len()) {
                let info = drawn(&self.events.explosion_prefabs, around);
                let chunk = reached[around.random().range(0, reached.len() as i32) as usize];
                instantiate(info, self.position_of(self.chunk(chunk)), around);
            }
        }
        if within.checks_structure_integrity_after {
            self.check_detach_non_supported_chunks(false, around);
        }
    }

    pub fn delete_chunks(&mut self) {
        self.chunks.clear();
        self.single_mesh_object = None;
    }

    pub fn collapse_chunks(&mut self, around: &mut impl Surroundings) {
        for chunk in self.still_there() {
            self.break_off(chunk, around);
        }
    }

    pub fn explode_chunks(&mut self, blast: Blast, upwards_modifier: f32, around: &mut impl Surroundings) {
        for chunk in self.still_there() {
            if self.break_off(chunk, around) {
                around.happens(explosion_force(chunk, blast.force, blast.position, upwards_modifier));
            }
        }
    }

    fn break_off(&mut self, chunk: usize, around: &mut impl Surroundings) -> bool {
        self.chunk_mut(chunk).adjacent_chunks.clear();
        let breaks_off = self.is_destructible_chunk(chunk) && !self.chunk(chunk).is_detached_chunk;
        if breaks_off {
            self.detach_from_object(chunk, false, around);
        }
        breaks_off
    }

    pub fn compute_chunks_relative_volume(&mut self) {
        let volume_of = |bounds: &Bounds| product(bounds.size().to_array());
        let volumes = self.chunks.iter().flatten().map(|chunk| volume_of(&chunk.bounds));
        let all = volumes.fold(0.0_f32, |sum, volume| (f64::from(sum) + volume) as f32);
        for chunk in self.chunks.iter_mut().flatten() {
            chunk.volume = volume_of(&chunk.bounds) as f32;
            chunk.relative_volume = chunk.volume / all;
        }
    }

    pub fn compute_chunks_mass(&mut self, total_mass: f32) {
        const LEAST: f32 = 0.001;
        for chunk in self.chunks.iter_mut().flatten() {
            if let Some(rigidbody) = &mut chunk.rigidbody {
                let mass = total_mass * chunk.relative_volume;
                rigidbody.mass = if mass < LEAST { LEAST } else { mass };
            }
        }
    }

    pub fn has_detached_chunks(&self) -> bool {
        self.is_detached
    }

    pub fn notify_chunk_detach(&mut self, around: &mut impl Surroundings) {
        if !self.is_detached {
            for collider in self.chunks.iter_mut().flatten().filter_map(|chunk| chunk.collider.as_mut()) {
                collider.is_trigger = false;
            }
        }
        self.is_detached = true;
        self.set_single_mesh_visibility(false);
        if let Some(call) = &self.events.detached_any_call {
            around.send_message(call, None);
        }
    }

    pub fn notify_detach_chunk_collision(&self, collision: &mut CollisionInfo, around: &mut impl Surroundings) {
        if let Some(call) = &self.events.detach_collision_call {
            around.send_message(call, Some(collision));
        }
        if !collision.cancel_collision_event {
            self.notify_detach_at(collision.collision_point, collision.is_main, around);
        }
    }

    pub fn notify_detach_at(&self, position: Vec3, is_main: bool, around: &mut impl Surroundings) {
        if is_main {
            tell_of(self.events.detach_sound, &self.events.detach_prefabs, position, around);
        }
    }

    pub fn notify_free_chunk_collision(&mut self, mut collision: CollisionInfo, around: &mut impl Surroundings) {
        if let Some(call) = &self.events.detached_collision_call {
            around.send_message(call, Some(&mut collision));
        }
        if collision.cancel_collision_event {
            return;
        }
        let at = collision.collision_point;
        let free = |timers: &mut Vec<f32>| timers.iter().position(|timer| *timer <= 0.0);
        if !self.events.detached_sounds.is_empty()
            && let Some(place) = free(&mut self.free_chunk_sound_timers)
        {
            let AudioClip { clip, seconds } = drawn(&self.events.detached_sounds, around);
            around.happens(Happening::Sound { clip, at });
            self.free_chunk_sound_timers[place] = seconds;
        }
        if self.events.detached_prefabs.is_empty() {
            return;
        }
        let info = drawn(&self.events.detached_prefabs, around);
        if let Some(place) = free(&mut self.free_chunk_prefab_timers) {
            self.free_chunk_prefab_timers[place] = instantiate(info, at, around).unwrap_or(f32::MAX);
        }
    }

    pub fn notify_impact(&self, position: Vec3, around: &mut impl Surroundings) {
        tell_of(self.events.impact_sound, &self.events.impact_prefabs, position, around);
    }

    pub fn reset_all_chunk_visited_flags(&mut self) {
        for chunk in self.chunks.iter_mut().flatten() {
            chunk.visited = false;
        }
    }

    pub fn add_support_plane(&mut self, source: Option<Bounds>) {
        self.support_planes.push(SupportPlane::new(&self.object, source));
    }

    pub fn compute_support_plane_intersections(&mut self) {
        let to_world = Matrix::of(&self.object);
        for chunk in self.still_there() {
            let own = self.chunk(chunk);
            let object = self.place_of(own);
            let meets = |plane: &SupportPlane| plane.intersects_with(&to_world, &object, &own.bounds, true);
            self.chunk_mut(chunk).is_support_chunk = self.support_planes.iter().any(meets);
        }
    }
}

pub(super) fn explosion_force(chunk: usize, force: f32, at: Vec3, upwards_modifier: f32) -> Happening {
    Happening::ExplosionForce { chunk, force, at, radius: 0.0, upwards_modifier }
}

fn drawn<T: Copy>(all: &[T], around: &mut impl Surroundings) -> T {
    all[around.random().range(0, all.len() as i32) as usize]
}

fn instantiate(info: PrefabInfo, at: Vec3, around: &mut impl Surroundings) -> Option<f32> {
    let PrefabInfo { min_life_time, max_life_time, game_object } = info;
    let dies = !approximately(min_life_time, 0.0) || !approximately(max_life_time, 0.0);
    let seconds_to_die = dies.then(|| around.random().between(min_life_time, max_life_time));
    around.happens(Happening::Prefab { game_object, at, seconds_to_die });
    seconds_to_die
}

fn tell_of(sound: Option<usize>, prefabs: &[PrefabInfo], at: Vec3, around: &mut impl Surroundings) {
    if let Some(clip) = sound {
        around.happens(Happening::Sound { clip, at });
    }
    if !prefabs.is_empty() {
        instantiate(drawn(prefabs, around), at, around);
    }
}

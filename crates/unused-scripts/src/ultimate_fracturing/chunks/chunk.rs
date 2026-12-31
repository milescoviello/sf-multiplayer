use sf_physics::math::Vec3;
use sf_physics::script::{direction, length, product};
use sf_physics::unity::{Local, Object};

use super::fractured_object::FracturedObject;
use crate::ultimate_fracturing::die_timer::DieTimer;
use crate::ultimate_fracturing::engine::{Bounds, Vec4};
use crate::ultimate_fracturing::vertex_data::Mesh;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AdjacencyInfo {
    pub chunk: usize,
    pub area: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CollisionInfo {
    pub chunk: usize,
    pub collision_point: Vec3,
    pub is_main: bool,
    pub cancel_collision_event: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rigidbody {
    pub is_kinematic: bool,
    pub mass: f32,
    pub velocity: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shape {
    Box,
    ConvexMesh,
    Hull,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Collider {
    pub shape: Shape,
    pub is_enabled: bool,
    pub is_trigger: bool,
    pub material: Option<usize>,
}

impl Collider {
    pub fn trigger(shape: Shape) -> Self {
        Self { shape, is_enabled: true, is_trigger: true, material: None }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Look {
    pub shadow_casting_mode: i32,
    pub receive_shadows: bool,
    pub lightmap_index: i32,
    pub lightmap_scale_offset: Vec4,
    pub light_probe_usage: i32,
}

#[derive(Clone, Debug)]
pub struct Renderer {
    pub is_enabled: bool,
    pub is_visible: bool,
    pub materials: Vec<Option<usize>>,
    pub look: Look,
}

#[derive(Clone, Debug)]
pub struct FracturedChunk {
    pub name: String,
    pub layer: i32,
    pub local: Local,
    pub is_in_the_object: bool,
    pub mesh: Mesh,
    pub bounds: Bounds,
    pub renderer: Renderer,
    pub collider: Option<Collider>,
    pub hulls: Vec<(Mesh, Collider)>,
    pub rigidbody: Option<Rigidbody>,
    pub die_timers: Vec<DieTimer>,
    pub split_sub_mesh_index: i32,
    pub dont_delete_after_broken: bool,
    pub is_support_chunk: bool,
    pub is_non_supported_chunk: bool,
    pub is_detached_chunk: bool,
    pub relative_volume: f32,
    pub volume: f32,
    pub has_concave_collider: bool,
    pub preview_decomposition_value: f32,
    pub random_material_color: Vec4,
    pub visited: bool,
    pub adjacent_chunks: Vec<AdjacencyInfo>,
    initial: Option<Local>,
    adjacent_chunks_copy: Vec<AdjacencyInfo>,
    invisible_timer: f32,
    non_supported_chunk_stored: bool,
}

impl FracturedChunk {
    pub fn new(name: String, mesh: Mesh, local: Local, renderer: Renderer) -> Self {
        const WHITE: Vec4 = [1.0; 4];
        Self {
            name,
            layer: 0,
            local,
            is_in_the_object: true,
            bounds: Bounds::of(&mesh.vertices),
            mesh,
            renderer,
            collider: None,
            hulls: vec![],
            rigidbody: None,
            die_timers: vec![],
            split_sub_mesh_index: -1,
            dont_delete_after_broken: false,
            is_support_chunk: false,
            is_non_supported_chunk: false,
            is_detached_chunk: false,
            relative_volume: 0.01,
            volume: 0.0,
            has_concave_collider: false,
            preview_decomposition_value: 0.0,
            random_material_color: WHITE,
            visited: false,
            adjacent_chunks: vec![],
            initial: None,
            adjacent_chunks_copy: vec![],
            invisible_timer: 0.0,
            non_supported_chunk_stored: false,
        }
    }

    pub fn awake(&mut self) {
        self.is_detached_chunk = false;
        self.go_back();
        self.adjacent_chunks_copy.clone_from(&self.adjacent_chunks);
        self.invisible_timer = 0.0;
        self.non_supported_chunk_stored = self.is_non_supported_chunk;
    }

    fn go_back(&mut self) {
        match self.initial {
            Some(initial) => self.local = initial,
            None => self.local.position = Vec3::ZERO,
        }
    }

    pub fn update(&mut self, delta_time: f32, detached_offscreen_life_time: Option<f32>) -> bool {
        if self.renderer.is_visible || !self.is_detached_chunk {
            self.invisible_timer = 0.0;
            return false;
        }
        self.invisible_timer += delta_time;
        detached_offscreen_life_time.is_some_and(|most| self.invisible_timer > most)
    }

    pub fn is_destructible_chunk(&self, support_chunks_are_indestructible: Option<bool>) -> bool {
        !support_chunks_are_indestructible.unwrap_or(true) || !self.is_support_chunk
    }

    pub fn reset_chunk(&mut self) {
        self.is_in_the_object = true;
        if let Some(rigidbody) = &mut self.rigidbody {
            rigidbody.is_kinematic = true;
        }
        if let Some(collider) = &mut self.collider {
            collider.is_trigger = true;
        }
        self.is_non_supported_chunk = self.non_supported_chunk_stored;
        self.is_detached_chunk = false;
        self.go_back();
        self.adjacent_chunks.clone_from(&self.adjacent_chunks_copy);
        self.invisible_timer = 0.0;
    }

    pub fn on_create_from_fractured_object(&mut self, split_sub_mesh_index: i32, color: [f32; 3]) {
        self.split_sub_mesh_index = split_sub_mesh_index;
        let [red, green, blue] = color;
        self.random_material_color = [red, green, blue, 0.7];
        self.initial = Some(self.local);
    }

    pub fn update_preview_decomposition_position(&mut self, decompose_radius: Option<f32>) {
        const WIDER_BY: f32 = 5.0;
        let initial = self.initial.map_or(Vec3::ZERO, |initial| initial.position);
        let share = decompose_radius.map_or(1.0, |radius| length(initial) / radius);
        let away = product([self.preview_decomposition_value, share, WIDER_BY]) as f32;
        self.local.position = initial + direction(initial) * away;
    }

    pub(super) fn break_away(&mut self, object: &Object) {
        self.non_supported_chunk_stored = self.is_non_supported_chunk;
        self.local = Object::world().taking_in(&object.holding(self.local));
        self.is_in_the_object = false;
        if let Some(rigidbody) = &mut self.rigidbody {
            rigidbody.is_kinematic = false;
        }
        if let Some(collider) = &mut self.collider {
            collider.is_trigger = false;
        }
        self.is_detached_chunk = true;
        self.is_non_supported_chunk = true;
    }

    pub fn colliders_mut(&mut self) -> impl Iterator<Item = &mut Collider> {
        self.collider.iter_mut().chain(self.hulls.iter_mut().map(|(_, collider)| collider))
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RayHit {
    pub chunk: Option<usize>,
    pub chunk_above: Option<usize>,
}

pub fn chunk_raycast(hit: Option<RayHit>) -> Option<usize> {
    hit.and_then(|hit| hit.chunk.or(hit.chunk_above))
}

impl FracturedObject {
    pub fn place_of(&self, chunk: &FracturedChunk) -> Object {
        if chunk.is_in_the_object { self.object.holding(chunk.local) } else { Object::world().holding(chunk.local) }
    }

    pub fn position_of(&self, chunk: &FracturedChunk) -> Vec3 {
        self.place_of(chunk).place().position
    }

    pub fn is_connected_to(&self, own: usize, chunk: usize) -> bool {
        let known = self.chunk(own).adjacent_chunks.iter().find(|adjacent| adjacent.chunk == chunk);
        known.is_some_and(|adjacent| adjacent.area > self.settings.chunk_connection_min_area)
    }

    pub fn connect_to(&mut self, own: usize, chunk: usize, area: f32) {
        if self.chunks[chunk].is_some() && !self.is_connected_to(chunk, own) {
            self.chunk_mut(own).adjacent_chunks.push(AdjacencyInfo { chunk, area });
            self.chunk_mut(chunk).adjacent_chunks.push(AdjacencyInfo { chunk: own, area });
        }
    }

    pub fn disconnect_from(&mut self, own: usize, chunk: usize) {
        if self.chunks[chunk].is_none() || !self.is_connected_to(chunk, own) {
            return;
        }
        self.forget_the_first(own, chunk);
        self.forget_the_first(chunk, own);
    }

    pub(super) fn forget_the_first(&mut self, own: usize, chunk: usize) {
        let adjacent = &mut self.chunk_mut(own).adjacent_chunks;
        if let Some(place) = adjacent.iter().position(|adjacent| adjacent.chunk == chunk) {
            adjacent.remove(place);
        }
    }
}

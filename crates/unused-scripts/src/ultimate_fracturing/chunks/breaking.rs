use sf_physics::math::{Vec3, vec3};
use sf_physics::script::length;

use super::chunk::CollisionInfo;
use super::fractured_object::{Blast, FracturedObject, Surroundings, explosion_force};
use crate::ultimate_fracturing::die_timer::DieTimer;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct OtherBody {
    pub is_kinematic: bool,
    pub mass: f32,
    pub velocity: Vec3,
    pub position: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OtherChunk {
    pub is_detached: bool,
    pub is_of_the_same_object: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Other {
    pub position: Vec3,
    pub chunk: Option<OtherChunk>,
    pub body: Option<OtherBody>,
}

impl FracturedObject {
    pub fn on_collision_enter(
        &mut self,
        own: usize,
        other: &Other,
        contact: Option<Vec3>,
        relative_velocity: Vec3,
        around: &mut impl Surroundings,
    ) {
        if let Some(contact) = contact {
            self.handle_collision(own, other, contact, length(relative_velocity), around);
        }
    }

    pub fn on_trigger_enter(&mut self, own: usize, other: &Other, around: &mut impl Surroundings) {
        let speed = other.body.map_or(0.0, |body| length(body.velocity));
        self.handle_collision(own, other, other.position, speed, around);
    }

    fn handle_collision(
        &mut self,
        own: usize,
        other: &Other,
        collision_point: Vec3,
        relative_speed: f32,
        around: &mut impl Surroundings,
    ) {
        let mass = other.body.map_or(f32::INFINITY, |body| body.mass);
        let is_main = CollisionInfo { chunk: own, collision_point, is_main: true, cancel_collision_event: false };
        if self.chunk(own).is_detached_chunk {
            let own_velocity = self.chunk(own).rigidbody.map_or(Vec3::ZERO, |body| body.velocity);
            let speed = length(other.body.map_or(Vec3::ZERO, |body| body.velocity) - own_velocity);
            if speed > self.events.detached_min_velocity && mass > self.events.detached_min_mass {
                self.notify_free_chunk_collision(is_main, around);
            }
            return;
        }
        let is_still = other.chunk.is_some() && other.body.is_some_and(|body| body.is_kinematic);
        let is_debris = other.chunk.is_some_and(|chunk| chunk.is_detached && chunk.is_of_the_same_object);
        let is_strong = relative_speed > self.events.detach_min_velocity && mass > self.events.detach_min_mass;
        let has_body = self.chunk(own).collider.is_some() && self.chunk(own).rigidbody.is_some();
        if is_still || is_debris || !is_strong || !has_body || !self.is_destructible_chunk(own) {
            return;
        }
        let mut collision = is_main;
        self.notify_detach_chunk_collision(&mut collision, around);
        if collision.cancel_collision_event {
            return;
        }
        let mut breaks = self.compute_random_connection_breaks(own, around);
        breaks.push(own);
        self.detach_from_object(own, true, around);
        for chunk in breaks {
            collision = CollisionInfo { chunk, is_main: false, cancel_collision_event: false, ..collision };
            if chunk != own {
                self.notify_detach_chunk_collision(&mut collision, around);
            }
            if collision.cancel_collision_event {
                continue;
            }
            self.detach_from_object(chunk, true, around);
            let Some(body) = other.body else { return };
            let force = relative_speed * self.events.detach_exit_force;
            around.happens(explosion_force(chunk, force, body.position, self.events.detach_upwards_modifier));
        }
    }

    pub fn impact(
        &mut self,
        own: usize,
        Blast { position, force }: Blast,
        radius: f32,
        also_impacts_free: bool,
        around: &mut impl Surroundings,
    ) {
        if self.chunk(own).rigidbody.is_some() && self.is_destructible_chunk(own) {
            if !self.chunk(own).is_detached_chunk {
                let mut breaks = self.compute_random_connection_breaks(own, around);
                breaks.push(own);
                self.detach_from_object(own, true, around);
                for chunk in breaks {
                    self.detach_from_object(chunk, true, around);
                    around.happens(explosion_force(chunk, force, position, 0.0));
                }
            }
            for chunk in self.get_destructible_chunks_in_radius(position, radius, also_impacts_free) {
                self.detach_from_object(chunk, true, around);
                around.happens(explosion_force(chunk, force, position, self.events.detach_upwards_modifier));
            }
        }
        self.notify_impact(position, around);
    }

    pub fn detach_from_object(&mut self, own: usize, checks_structure: bool, around: &mut impl Surroundings) {
        let is_fixed = !self.is_destructible_chunk(own) || self.chunk(own).is_detached_chunk;
        if is_fixed || self.chunk(own).rigidbody.is_none() {
            return;
        }
        let object = self.object.clone();
        let chunk = self.chunk_mut(own);
        chunk.break_away(&object);
        let adjacent = std::mem::take(&mut chunk.adjacent_chunks);
        for adjacent in adjacent {
            if self.chunks[adjacent.chunk].is_some() {
                self.forget_the_first(adjacent.chunk, own);
            }
        }
        self.notify_chunk_detach(around);
        if checks_structure {
            self.check_detach_non_supported_chunks(false, around);
        }
        if !self.chunk(own).dont_delete_after_broken {
            let [least, most] = self.events.detached_life_time;
            let seconds_to_die = around.random().between(least, most);
            self.chunk_mut(own).die_timers.push(DieTimer::after(seconds_to_die));
        }
    }

    pub fn compute_random_connection_breaks(&mut self, own: usize, around: &mut impl Surroundings) -> Vec<usize> {
        self.reset_all_chunk_visited_flags();
        let mut breaks = Vec::new();
        self.compute_random_connection_breaks_recursive(own, &mut breaks, 1, around);
        breaks
    }

    fn compute_random_connection_breaks_recursive(
        &mut self,
        own: usize,
        breaks: &mut Vec<usize>,
        level: i32,
        around: &mut impl Surroundings,
    ) {
        if std::mem::replace(&mut self.chunk_mut(own).visited, true) {
            return;
        }
        for adjacent in self.chunk(own).adjacent_chunks.clone() {
            let holds = self.chunks[adjacent.chunk].as_ref().is_some_and(|chunk| !chunk.visited)
                && self.is_destructible_chunk(adjacent.chunk)
                && adjacent.area > self.settings.chunk_connection_min_area;
            if !holds {
                continue;
            }
            let strength = f64::from(self.settings.chunk_connection_strength) * f64::from(level);
            if f64::from(around.random().value()) > strength {
                self.compute_random_connection_breaks_recursive(adjacent.chunk, breaks, level + 1, around);
                breaks.push(adjacent.chunk);
            }
        }
    }

    pub fn check_detach_non_supported_chunks(&mut self, force_immediate: bool, around: &mut impl Surroundings) {
        if force_immediate {
            self.find_non_supported_chunks(|object, chunk| object.detach_from_object(chunk, false, around));
        } else {
            self.checks_detached = true;
        }
    }

    pub fn mark_non_supported_chunks(&mut self) {
        for chunk in self.chunks.iter_mut().flatten() {
            chunk.is_non_supported_chunk = false;
        }
        self.find_non_supported_chunks(|object, chunk| object.chunk_mut(chunk).is_non_supported_chunk = true);
    }

    fn find_non_supported_chunks(&mut self, mut gives_way: impl FnMut(&mut Self, usize)) {
        const NO_LIMIT: f64 = 1e16;
        if !self.settings.generate_chunk_connection_info {
            return;
        }
        let mut open = self.still_there();
        open.retain(|chunk| !self.chunk(*chunk).is_detached_chunk && !self.chunk(*chunk).is_support_chunk);
        self.reset_all_chunk_visited_flags();
        while let Some(first) = open.first().copied() {
            if self.chunk(first).is_detached_chunk {
                self.chunk_mut(first).is_non_supported_chunk = true;
                open.remove(0);
                continue;
            }
            let (mut together, mut support) = (Vec::new(), Vec::new());
            let is_supported = self.are_supported_chunks_recursive(first, &mut together, &mut support);
            open.retain(|chunk| !together.contains(chunk));
            let reach = self.settings.chunk_horizontal_radius_support_strength;
            if is_supported && f64::from(reach) >= NO_LIMIT {
                continue;
            }
            for chunk in together {
                let is_held = is_supported
                    && (self.chunk(chunk).is_support_chunk || self.away_from_support(chunk, &support) <= reach);
                if !is_held {
                    gives_way(self, chunk);
                }
            }
        }
    }

    fn away_from_support(&self, own: usize, support: &[usize]) -> f32 {
        let position = |chunk: usize| self.position_of(self.chunk(chunk));
        let away = |other: &usize| {
            let between = position(own) - position(*other);
            length(vec3(between.x, 0.0, between.z))
        };
        let nearer = |least: f32, away: f32| if away < least { away } else { least };
        support.iter().filter(|other| **other != own).map(away).fold(f32::MAX, nearer)
    }

    fn are_supported_chunks_recursive(
        &mut self,
        own: usize,
        together: &mut Vec<usize>,
        support: &mut Vec<usize>,
    ) -> bool {
        if std::mem::replace(&mut self.chunk_mut(own).visited, true) {
            return false;
        }
        together.push(own);
        let mut is_supported = self.chunk(own).is_support_chunk;
        if is_supported {
            support.push(own);
        }
        for adjacent in self.chunk(own).adjacent_chunks.clone() {
            if self.chunks[adjacent.chunk].is_some() && adjacent.area >= self.settings.chunk_connection_min_area {
                is_supported |= self.are_supported_chunks_recursive(adjacent.chunk, together, support);
            }
        }
        is_supported
    }

    pub fn update_chunks(&mut self, delta_time: f32) {
        let most = self.events.detached_offscreen_life_time;
        for place in &mut self.chunks {
            if place.as_mut().is_some_and(|chunk| chunk.update(delta_time, Some(most))) {
                *place = None;
            }
        }
    }
}

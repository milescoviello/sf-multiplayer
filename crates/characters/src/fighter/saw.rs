use sf_maps::evaluate;
use sf_physics::Scene;
use sf_physics::casts::Hit;
use sf_physics::math::{Transform, Vec3, vec3};
use sf_physics::script::{direction, turn_turn, turn_vector};
use sf_physics::unity::{Object, from_euler_degrees, look_along, stored_rotation};
use sf_stage::Stage;

use super::Fighter;
use crate::Event;
use crate::anatomy::Anatomy;
use crate::inside_unit_sphere::inside_unit_sphere;
use crate::saw::{MutlipleRaycastParticles, Saw, SawState, local, object_for};

const UNIT: Vec3 = vec3(1.0, 1.0, 1.0);
const RAY_LENGTH: f32 = 0.8;
const LONGEST_FRAME: f32 = 0.02;
const UP: Vec3 = vec3(0.0, 1.0, 0.0);

fn lerp(now: f32, wanted: f32, share: f32) -> f32 {
    now + (wanted - now) * share.clamp(0.0, 1.0)
}

fn update_spin(saw_state: &mut SawState, saw: &Saw, since_attack: f32, is_active: bool, seconds: f32) {
    if saw_state.spin_delay > 0.0 {
        saw_state.spin_delay -= seconds;
        return;
    }
    let mut speed = 1.0;
    if !saw.ignore_character_stuff {
        if saw.spin_when_shooting {
            let wanted = f32::from(since_attack < 0.2 || is_active);
            saw_state.spin_multiplier = lerp(saw_state.spin_multiplier, wanted, seconds * 5.0);
        } else {
            saw_state.spin_multiplier = 0.0;
        }
    }
    if saw.spin_seconds_to_start != 0.0 {
        if saw_state.spin_started < 1.0 {
            saw_state.spin_started = (saw_state.spin_started + seconds / saw.spin_seconds_to_start).min(1.0);
        } else {
            saw_state.spin_started = 1.0;
        }
        speed = evaluate(&saw.spin_start_curve, saw_state.spin_started);
    }
    let delta = saw.degrees_per_second.map(|degrees| degrees * seconds * speed * saw_state.spin_multiplier);
    saw_state.spin = stored_rotation(turn_turn(saw_state.spin, from_euler_degrees(delta)));
}

fn ray(scene: &mut Scene, from: Vec3, along: Vec3, mask: u32) -> Option<Hit> {
    scene.nearest_on_a_ray(from, along, RAY_LENGTH, |shape| mask >> (shape.layer % 32) & 1 == 1).map(|(_, hit)| hit)
}

impl Fighter {
    pub(super) fn update_saw(&mut self, anatomy: &Anatomy, stage: &mut Stage, seconds: f32) {
        let since_attack = self.fighting.counter;
        let Fighter { held, shakes, events, .. } = self;
        let Some(held) = held.as_mut() else { return };
        let Some(saw) = anatomy.armory[held.weapon].saw.clone() else { return };
        let is_active = held.is_active;
        let Some(saw_state) = held.saw.as_mut() else { return };
        let seconds = seconds.max(0.0);
        update_spin(saw_state, &saw, since_attack, is_active, seconds.clamp(0.0, LONGEST_FRAME));
        let Some(MutlipleRaycastParticles { teeth, mask }) = &saw.sparks else { return };
        saw_state.hit_value = lerp(saw_state.hit_value, 0.1, seconds * 15.0);
        saw_state.cutoff = lerp(saw_state.cutoff, 22000.0 * saw_state.hit_value, seconds * 25.0);
        saw_state.volume = lerp(saw_state.volume, saw_state.hit_value * 0.8, seconds * 25.0);
        let root_object = Object::world().holding_at(&saw_state.place, UNIT);
        for tooth in teeth {
            let place = object_for(anatomy, &saw, saw_state, *tooth).place();
            let up = turn_vector(place.rotation, UP);
            let from = place.position - up * 0.5;
            let Some(hit) = ray(&mut stage.scene, from, up, *mask) else { continue };
            let particle_place = Transform { position: hit.point, rotation: look_along(hit.normal) };
            saw_state.particle = Some(root_object.local(&particle_place, local(anatomy, saw.particle).scale));
            saw_state.hit_value += (1.0 - saw_state.hit_value) * seconds * 8.0;
            events.push(Event::SawHit { at: hit.point, normal: hit.normal });
            shakes.push(direction(hit.point) * stage.random.value() * seconds);
        }
        shakes.push(inside_unit_sphere(&mut stage.random) * seconds * 0.2);
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use sf_maps::draw::Art;
    use sf_maps::{Collider, Node, Part, Shape, Surface, Tree};
    use sf_physics::math::{Quat, vec3};
    use sf_stage::Stage;

    use super::*;
    use crate::{Anatomy, Brawl, Input, Moment};

    #[test]
    #[ignore = "needs the game's files in SF_GAME_DATA"]
    fn saw_rays_emit_hits_particles_and_shakes() {
        let data = PathBuf::from(std::env::var("SF_GAME_DATA").expect("SF_GAME_DATA"));
        let mut art = Art::open(&data).expect("art");
        let shots = art.shots().expect("shots");
        let (makes, pictures) = art.makes().expect("makes");
        let anatomy = Anatomy::read(&sf_maps::character(&data).expect("character"))
            .expect("anatomy")
            .with_drops(sf_maps::dropped_weapons(&data).expect("drops"))
            .with_shots(&shots)
            .with_makes(makes)
            .with_bursts(&pictures.effects);
        assert!(anatomy.armory[43].saw.is_some() && anatomy.armory[0].saw.is_none(), "one weapon needs the saw");
        let pack = sf_maps::extract(&data).expect("pack").pack;
        let map = pack.maps.iter().find(|map| map.scene == 1).expect("map 1");
        let mut stage = Stage::new(&pack.physics);
        stage.add(&map.tree, None);
        let wall = Tree {
            name: "Wall".into(),
            nodes: vec![Node {
                name: "Wall".into(),
                parent: None,
                active: true,
                layer: 0,
                position: [0.0, 6.3, 1.3],
                rotation: [0.0, 0.0, 0.0, 1.0],
                scale: [2.0, 2.0, 0.1],
                parts: vec![Part::Collider(Collider {
                    file_order: 0,
                    shape: Shape::Box { center: [0.0; 3], size: [1.0; 3] },
                    trigger: false,
                    enabled: true,
                    surface: Surface::default(),
                    hazard: None,
                })],
                file_orders: vec![],
            }],
        };
        stage.add(&wall, None);
        let mut brawl = Brawl::new(anatomy);
        brawl.is_fight_on = true;
        let fighter = brawl.join(&mut stage, vec3(0.0, 5.0, 0.0)).expect("player");
        brawl.fighters[fighter].take(43);
        let moment = Moment { seconds: 1.0 / 60.0, real_seconds: 1.0 / 60.0 };
        let mut hits = 0;
        let mut shakes = 0;
        for _ in 0..20 {
            brawl.step(&mut stage);
            brawl.fighters[fighter].input = Input::default();
            brawl.every_frame(&mut stage, moment);
            hits +=
                brawl.fighters[fighter].events.drain(..).filter(|event| matches!(event, Event::SawHit { .. })).count();
            shakes = shakes.max(brawl.fighters[fighter].shakes.len());
        }
        assert!(hits > 0, "the saw rays did not hit the wall");
        assert!(shakes > 0, "the saw did not shake the camera");
        let saw_state = brawl.fighters[fighter].held.as_ref().and_then(|held| held.saw.as_ref()).expect("saw state");
        assert!(saw_state.particle.is_some(), "a hit did not place the particle");
        assert!(saw_state.hit_value > 0.1, "hits did not raise hitValue");
        assert!(saw_state.spin != Quat::IDENTITY, "the saw did not spin");
    }
}

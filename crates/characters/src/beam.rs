use sf_maps::Part;
use sf_physics::Cast;
use sf_physics::casts;
use sf_physics::math::Vec3;
use sf_physics::script::{length, turn_vector};
use sf_physics::unity::Object;
use sf_stage::{Level, Stage};

use crate::body_part::{BodyPart, Wound};
use crate::devices::{Scorch, explosions, parts};
use crate::explosion::Explosion;
use crate::fighter::Brawl;
use crate::health_handler::DamageType;

const FORWARD: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };

#[derive(Clone, Copy, Debug)]
pub(crate) struct Beam {
    seconds: f32,
    node: usize,
    ends: [Vec3; 2],
    explosion: usize,
    damage: f32,
    shake: f32,
    is_spent: bool,
    comes_back: bool,
}

impl Beam {
    pub(crate) fn all_of(level: &Level) -> Vec<Self> {
        let beam = |(node, part): (usize, &Part)| match *part {
            Part::Beam { seconds, from, to, explosion, damage, shake } => {
                let ends = [from, to].map(|end| level.place_of(end as usize).position);
                let explosion = explosion as usize;
                Some(Self { seconds, node, ends, explosion, damage, shake, is_spent: false, comes_back: false })
            }
            _ => None,
        };
        parts(&level.tree).filter_map(beam).collect()
    }
}

impl Brawl {
    pub(crate) fn charge_the_beams(&mut self, stage: &mut Stage, id: u64, seconds: f32) {
        let Some(device) = self.devices.get_mut(&id) else { return };
        let mut lit = Vec::new();
        for (index, beam) in device.beams.iter_mut().enumerate().filter(|(_, beam)| !beam.is_spent) {
            beam.seconds -= seconds;
            if beam.seconds < 0.0 {
                (beam.is_spent, beam.comes_back) = (true, true);
                self.shakes.push(turn_vector(device.level.place_of(beam.node).rotation, FORWARD) * beam.shake);
                lit.push((index, *beam));
            }
        }
        for (index, beam) in lit {
            self.light_a_beam(stage, id, index, &beam);
        }
    }

    pub(crate) fn send_the_beams_back(&mut self, stage: &mut Stage, id: u64) {
        let Some(device) = self.devices.get_mut(&id) else { return };
        let mut lit = Vec::new();
        for (index, beam) in device.beams.iter_mut().enumerate() {
            if std::mem::take(&mut beam.comes_back) {
                let [from, to] = beam.ends;
                lit.push((index, Beam { ends: [to, from], ..*beam }));
            }
        }
        for (index, beam) in lit {
            self.light_a_beam(stage, id, index, &beam);
        }
    }

    fn light_a_beam(&mut self, stage: &mut Stage, id: u64, index: usize, beam: &Beam) {
        const SPARES_THE_MUZZLE: f32 = 0.6;
        let Some(device) = self.devices.get(&id) else { return };
        let (by, level) = (device.by, &device.level);
        let own = level.place_of(beam.node);
        let forward = turn_vector(own.rotation, FORWARD);
        let holder = level.tree.nodes[beam.explosion].parent;
        let holder = holder.map_or_else(Object::world, |holder| level.object_of(holder as usize));
        let explosions = explosions(&level.tree, beam.explosion).map(|own| Explosion::new(own, None));
        let explosions: Vec<Explosion> = explosions.collect();
        let [from, to] = beam.ends;
        let (reach, along) = (length(to - from), casts::direction(to - from));
        for (shape, hit) in stage.scene.all_in_the_way(&Cast { from, along, reach, radius: 0.0 }, |_| true) {
            let body = stage.scene.shapes[shape].body;
            let struck = body.and_then(|body| self.owners.get(&body).copied());
            let is_own = by.is_some() && struck.map(|(target, _)| target) == by;
            if length(hit.point - own.position) < SPARES_THE_MUZZLE || is_own {
                continue;
            }
            self.scorches.push(Scorch { device: id, beam: index, at: hit.point, toward: hit.normal });
            let there = holder.point(holder.inverse_point(hit.point));
            for explosion in &explosions {
                explosion.explode(self, stage, there);
            }
            if let Some(body) = body {
                let wound = Wound { damage: beam.damage, position: hit.point, direction: forward, damager: by };
                BodyPart::take_damage_with_particle(self, stage, body, wound, DamageType::Other);
            }
        }
    }
}

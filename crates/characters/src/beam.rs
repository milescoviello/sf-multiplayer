use sf_maps::{Explosion, Part};
use sf_physics::casts::{self, ray};
use sf_physics::math::Vec3;
use sf_physics::script::{length, turn_vector};
use sf_physics::unity::Object;
use sf_stage::{Level, Stage};

use crate::devices::{Scorch, explosions, parts};
use crate::fighter::{Brawl, Means, Piece};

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
}

impl Beam {
    pub(crate) fn all_of(level: &Level) -> Vec<Self> {
        let beam = |(node, part): (usize, &Part)| match *part {
            Part::Beam { seconds, from, to, explosion, damage, shake } => {
                let ends = [from, to].map(|end| level.place_of(end as usize).position);
                Some(Self { seconds, node, ends, explosion: explosion as usize, damage, shake, is_spent: false })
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
                beam.is_spent = true;
                self.shakes.push(turn_vector(device.level.place_of(0).rotation, FORWARD) * beam.shake);
                let [from, to] = beam.ends;
                lit.extend([(index, *beam), (index, Beam { ends: [to, from], ..*beam })]);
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
        let muzzle = level.place_of(beam.node).position;
        let holder = level.tree.nodes[beam.explosion].parent;
        let holder = holder.map_or_else(Object::world, |holder| level.object_of(holder as usize));
        let explosions: Vec<Explosion> = explosions(&level.tree, beam.explosion).copied().collect();
        let [from, to] = beam.ends;
        let (reach, along) = (length(to - from), casts::direction(to - from));
        let shapes = (0..stage.scene.shapes.len()).filter_map(|shape| {
            let own = &stage.scene.shapes[shape];
            let place = own.body.map_or(own.place, |body| stage.scene.bodies[body].pose().child(&own.place));
            Some((own.body, ray(&own.form, &place, from, along, reach)?))
        });
        let facets = self.facets.iter().filter_map(|facet| Some((None, facet.meets(from, along, reach)?)));
        for (body, hit) in shapes.chain(facets).collect::<Vec<_>>() {
            let struck = body.and_then(|body| self.owners.get(&body).copied());
            let is_own = by.is_some() && struck.map(|(target, _)| target) == by;
            if length(hit.point - muzzle) < SPARES_THE_MUZZLE || is_own {
                continue;
            }
            self.scorches.push(Scorch { device: id, beam: index, at: hit.point, toward: hit.normal });
            let there = holder.point(holder.inverse_point(hit.point));
            for explosion in &explosions {
                self.blast(stage, there, explosion, None, None);
            }
            if by.is_some_and(|by| self.fighters[by].is_moved_elsewhere()) {
                continue;
            }
            match struck.zip(by) {
                Some(((target, Piece::Limb(limb)), by)) => {
                    let damage = beam.damage * self.anatomy.softness[limb as usize];
                    self.wound(by, target, damage, Means::Shot, Some((hit.point, along)));
                }
                Some(((target, Piece::Weapon), _)) => self.hurt_the_weapon_of(stage, target, beam.damage),
                None => body.into_iter().for_each(|body| self.hurt_the_snake(body, |softness| beam.damage * softness)),
            }
        }
    }
}

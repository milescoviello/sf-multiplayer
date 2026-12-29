use std::collections::HashMap;

use fastrand::Rng;
use glam::{Affine3A, Mat3A, Quat, Vec2, Vec3};
use sf_characters::{Bullet, BulletState, Burst, Source, Volley};
use sf_maps::draw::{Flight, Pictures, Shot};
use sf_physics::math;

use crate::figure::Outline;
use crate::noises::{Hum, Noise, Sounding};
use crate::particles::Emitter;
use crate::place::facing;
use crate::sight::{Seen, Sight};
use crate::weapons::Model;

const LEFT_BEHIND_BY_A_HIT: &str = "RemoveParticles";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fired {
    pub from: Vec2,
    pub toward: Vec2,
    pub snake: Option<u16>,
}

struct Kind {
    sight: Sight,
    flights: Vec<Flight>,
    bursts: Vec<Option<usize>>,
    ends_with_a_hit: Vec<usize>,
}

struct Flying {
    volley: u64,
    source: Source,
    root: Affine3A,
    bullets: Vec<Bullet>,
    seen: Seen,
}

pub struct Shots {
    kinds: HashMap<Source, Kind>,
    gravity: f32,
    flying: Vec<Flying>,
    random: Rng,
    noises: Vec<Sounding>,
    last_seen: u64,
    pub sparks: usize,
}

fn flat(v: math::Vec3) -> Vec2 {
    Vec2::new(v.y, v.z)
}

fn place(bullet: &Bullet) -> Affine3A {
    let turn = Quat::from_xyzw(bullet.turn.x, bullet.turn.y, bullet.turn.z, bullet.turn.w);
    Affine3A::from_rotation_translation(turn, Vec3::from_array(bullet.at.to_array()))
}

pub fn volleys<'a>(shots: &'a [Option<Shot>], pictures: &'a Pictures) -> impl Iterator<Item = (Source, &'a Shot)> {
    let shots = shots.iter().enumerate().filter_map(|(weapon, shot)| Some((Source::Shot(weapon), shot.as_ref()?)));
    let effects = pictures.effects.iter().enumerate().map(|(effect, shot)| (Source::Effect(effect), shot));
    shots.chain(effects).filter(|(_, shot)| !shot.flights.is_empty())
}

impl Kind {
    fn new(shot: &Shot, first_spark: usize) -> Self {
        let nodes = &shot.scene.nodes;
        let first_child = |node: usize| nodes.iter().position(|data| data.parent == Some(node));
        let is_left = |node: &usize| nodes[*node].scripts.iter().any(|name| &**name == LEFT_BEHIND_BY_A_HIT);
        Self {
            bursts: shot.flights.iter().map(|flight| first_child(flight.node)).collect(),
            flights: shot.flights.clone(),
            ends_with_a_hit: (0..nodes.len()).filter(is_left).collect(),
            sight: Sight::new(&shot.scene, first_spark),
        }
    }

    fn bullet_of(&self, node: usize) -> Option<usize> {
        self.flights.iter().position(|flight| self.sight.is_under(node, flight.node))
    }

    fn is_gone(&self, node: usize, bullets: &[Bullet]) -> bool {
        let Some(bullet) = self.bullet_of(node).map(|index| &bullets[index]) else { return false };
        let ended = || self.ends_with_a_hit.iter().any(|above| self.sight.is_under(node, *above));
        bullet.state == BulletState::Gone || (bullet.burst_toward.is_some() && ended())
    }

    fn world(&self, root: Affine3A, bullets: &[Bullet]) -> Vec<Affine3A> {
        self.sight.placed.changed(|node, mut placed| {
            if node == 0 {
                placed = root * placed;
            }
            if let Some(index) = self.flights.iter().position(|flight| flight.node == node) {
                placed = place(&bullets[index]);
            }
            if let Some(index) = self.bursts.iter().position(|burst| *burst == Some(node)) {
                let (scale, turn, _) = placed.to_scale_rotation_translation();
                let turn = bullets[index].burst_toward.map_or(turn, |toward| facing(flat(toward)));
                let scale = bullets[index].collision.scale_of_its_look().map_or(scale, Vec3::splat);
                placed.matrix3 = Mat3A::from_quat(turn) * Mat3A::from_diagonal(scale);
            }
            placed
        })
    }
}

impl Shots {
    pub fn new(shots: &[Option<Shot>], pictures: &Pictures, gravity: f32) -> Self {
        let mut sparks = 0;
        let kinds = volleys(shots, pictures).map(|(source, shot)| {
            let first = sparks;
            sparks += shot.scene.particles.len();
            (source, Kind::new(shot, first))
        });
        let kinds = kinds.collect();
        Self { kinds, gravity, flying: Vec::new(), random: Rng::new(), noises: Vec::new(), last_seen: 0, sparks }
    }

    pub fn clear(&mut self) {
        self.flying.clear();
    }

    fn begin(&mut self, volley: &Volley) {
        let Some(kind) = self.kinds.get(&volley.source) else { return };
        let (position, q) = (volley.root.position, volley.root.rotation);
        let turn = Quat::from_xyzw(q.x, q.y, q.z, q.w);
        let root = Affine3A::from_rotation_translation(turn, Vec3::from_array(position.to_array()));
        let world = kind.world(root, &volley.bullets);
        let seen = kind.sight.begin(&world, self.gravity, &mut self.random);
        let (id, source, bullets) = (volley.id, volley.source, volley.bullets.clone());
        self.flying.push(Flying { volley: id, source, root, bullets, seen });
    }

    pub fn follow(&mut self, volleys: &[Volley], bursts: &[Burst], seconds: f32) {
        self.flying.retain_mut(|flying| {
            let own = volleys.iter().find(|volley| volley.id == flying.volley);
            own.is_some_and(|own| {
                flying.bullets.clone_from(&own.bullets);
                true
            })
        });
        let last = self.last_seen;
        for volley in volleys.iter().filter(|volley| volley.id > last) {
            self.begin(volley);
            self.last_seen = volley.id;
        }
        for burst in bursts {
            if let Source::Shot(weapon) = burst.source {
                let noise = Noise::Hit { weapon: weapon as u8, after_seconds: burst.after_seconds };
                self.noises.push(Sounding { by: None, noise });
            }
            let flying = self.flying.iter_mut().find(|flying| flying.volley == burst.volley);
            if let Some((flying, kind)) = flying.zip(self.kinds.get(&burst.source)) {
                flying.burst(kind, burst.bullet);
            }
        }
        for flying in &mut self.flying {
            let Some(kind) = self.kinds.get(&flying.source) else { continue };
            flying.step(kind, seconds);
        }
    }

    pub fn take_noises(&mut self) -> Vec<Sounding> {
        std::mem::take(&mut self.noises)
    }

    fn each(&self) -> impl Iterator<Item = (&Kind, &Flying)> {
        self.flying.iter().filter_map(|flying| Some((self.kinds.get(&flying.source)?, flying)))
    }

    pub fn hums(&self) -> impl Iterator<Item = Hum> {
        const NOT_A_DEVICE: u64 = 1 << 62;
        self.each().flat_map(|(kind, flying)| {
            let hums =
                kind.sight.hums(&flying.seen, NOT_A_DEVICE | flying.volley, |node| kind.sight.placed.shown[node]);
            hums.map(|(_, hum)| hum)
        })
    }

    pub fn models(&self) -> impl Iterator<Item = (Model, Affine3A)> {
        self.each().flat_map(|(_, flying)| {
            let bullets = flying.bullets.iter().enumerate().filter(|(_, bullet)| bullet.state != BulletState::Gone);
            bullets.map(|(flight, bullet)| (Model::Shot { source: flying.source, flight: flight as u8 }, place(bullet)))
        })
    }

    pub fn emitters(&self) -> impl Iterator<Item = (usize, &Emitter)> {
        self.each().flat_map(|(kind, flying)| {
            kind.sight
                .emitters(&flying.seen, |node| kind.sight.placed.shown[node] && !kind.is_gone(node, &flying.bullets))
        })
    }

    pub fn ribbons(&self) -> impl Iterator<Item = (usize, Outline)> {
        self.each()
            .flat_map(|(kind, flying)| kind.sight.ribbons(&flying.seen, |node| !kind.is_gone(node, &flying.bullets)))
    }
}

impl Flying {
    fn burst(&mut self, kind: &Kind, bullet: usize) {
        let Some(burst) = kind.bursts[bullet] else { return };
        self.seen.play(&kind.sight, |node| kind.sight.is_under(node, burst));
    }

    fn step(&mut self, kind: &Kind, seconds: f32) {
        let world = kind.world(self.root, &self.bullets);
        self.seen.step(&kind.sight, &world, seconds);
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use glam::{Mat3A, Quat};
    use sf_characters::{Brawl, Source, puppet::puppet};
    use sf_maps::PhysicsSettings;
    use sf_physics::math::{Quat as MathQuat, Transform, vec3};
    use sf_stage::Stage;

    use super::place;

    #[test]
    fn a_needle_keeps_its_recorded_roll_when_drawn() {
        let mut anatomy = puppet();
        let mut shot = anatomy.armory[0].shot.clone().expect("the gun shoots");
        shot.flights[0].settings.forward.ignore_rotation = true;
        anatomy.bursts = Arc::new(vec![shot]);
        let settings = PhysicsSettings::default();
        let mut stage = Stage::new(&settings);
        let mut brawl = Brawl::new(anatomy);
        brawl.is_fight_on = true;
        assert!(brawl.join(&mut stage, vec3(0.0, 0.0, 0.0)).is_some());
        let root = Transform { position: vec3(0.0, 0.0, 0.0), rotation: MathQuat { x: -1.0, y: 0.0, z: 0.0, w: 0.0 } };
        brawl.make(&mut stage, Source::Effect(0), root, None);
        assert_eq!(brawl.volleys.len(), 1);
        let placed = place(&brawl.volleys[0].bullets[0]);
        let expected = Mat3A::from_quat(Quat::from_xyzw(-1.0, 0.0, 0.0, 0.0));
        let actual = placed.matrix3.to_cols_array();
        let wanted = expected.to_cols_array();
        assert!(actual.iter().zip(wanted).all(|(a, e)| (*a - e).abs() < 1e-6), "{actual:?}");
    }
}

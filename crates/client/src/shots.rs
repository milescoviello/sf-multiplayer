use fastrand::Rng;
use glam::{Affine3A, Mat3A, Quat, Vec2, Vec3};
use sf_characters::{Bullet, BulletState, Burst, Volley};
use sf_maps::draw::{Flight, ParticleSystem, Shot, TrailLook};
use sf_physics::math;

use crate::figure::Outline;
use crate::noises::Noise;
use crate::particles::Emitter;
use crate::place::{Placed, facing};
use crate::trail::Trail;
use crate::weapons::Model;

const LEFT_BEHIND_BY_A_HIT: &str = "RemoveParticles";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Fired {
    pub from: Vec2,
    pub toward: Vec2,
}

struct Spark {
    node: usize,
    system: ParticleSystem,
    own_scale: Vec3,
}

struct Kind {
    placed: Placed,
    flights: Vec<Flight>,
    bursts: Vec<Option<usize>>,
    parents: Vec<Option<usize>>,
    ends_with_a_hit: Vec<usize>,
    first_spark: usize,
    sparks: Vec<Spark>,
    trails: Vec<(usize, TrailLook)>,
}

struct Flying {
    volley: u64,
    kind: usize,
    root: Affine3A,
    bullets: Vec<Bullet>,
    emitters: Vec<Emitter>,
    trails: Vec<Trail>,
}

pub struct Shots {
    kinds: Vec<Option<Kind>>,
    gravity: f32,
    flying: Vec<Flying>,
    random: Rng,
    noises: Vec<Noise>,
    last_seen: u64,
}

fn flat(v: math::Vec3) -> Vec2 {
    Vec2::new(v.y, v.z)
}

fn place(bullet: &Bullet) -> Affine3A {
    Affine3A::from_rotation_translation(facing(flat(bullet.toward)), Vec3::from_array(bullet.at.to_array()))
}

impl Kind {
    fn new(shot: &Shot, first_spark: usize) -> Self {
        let nodes = &shot.scene.nodes;
        let placed = Placed::of(&shot.scene);
        let first_child = |node: usize| nodes.iter().position(|data| data.parent == Some(node));
        let spark = |particles: &sf_maps::draw::Particles| Spark {
            node: particles.node,
            system: particles.system.clone(),
            own_scale: nodes[particles.node].scale.into(),
        };
        let is_left = |node: &usize| nodes[*node].scripts.iter().any(|name| &**name == LEFT_BEHIND_BY_A_HIT);
        let shown = |node: usize| placed.shown[node];
        Self {
            bursts: shot.flights.iter().map(|flight| first_child(flight.node)).collect(),
            flights: shot.flights.clone(),
            parents: nodes.iter().map(|node| node.parent).collect(),
            ends_with_a_hit: (0..nodes.len()).filter(is_left).collect(),
            first_spark,
            sparks: shot.scene.particles.iter().map(spark).collect(),
            trails: shot.scene.trails.iter().filter(|(node, _)| shown(*node)).cloned().collect(),
            placed,
        }
    }

    fn is_under(&self, node: usize, above: usize) -> bool {
        std::iter::successors(Some(node), |node| self.parents[*node]).any(|node| node == above)
    }

    fn bullet_of(&self, node: usize) -> Option<usize> {
        self.flights.iter().position(|flight| self.is_under(node, flight.node))
    }

    fn is_gone(&self, node: usize, bullets: &[Bullet]) -> bool {
        let Some(bullet) = self.bullet_of(node).map(|index| &bullets[index]) else { return false };
        let ended = || self.ends_with_a_hit.iter().any(|above| self.is_under(node, *above));
        bullet.state == BulletState::Gone || (bullet.burst_toward.is_some() && ended())
    }

    fn world(&self, root: Affine3A, bullets: &[Bullet]) -> Vec<Affine3A> {
        self.placed.changed(|node, mut placed| {
            if node == 0 {
                placed = root * placed;
            }
            if let Some(index) = self.flights.iter().position(|flight| flight.node == node) {
                placed = place(&bullets[index]);
            }
            let burst = self.bursts.iter().position(|burst| *burst == Some(node));
            if let Some(toward) = burst.and_then(|index| bullets[index].burst_toward) {
                placed.matrix3 = Mat3A::from_quat(facing(flat(toward)));
            }
            placed
        })
    }
}

impl Shots {
    pub fn new(shots: &[Option<Shot>], gravity: f32) -> Self {
        let mut sparks = 0;
        let mut kind = |shot: &Shot| {
            let first = sparks;
            sparks += shot.scene.particles.len();
            Kind::new(shot, first)
        };
        let kinds = shots.iter().map(|shot| shot.as_ref().map(&mut kind)).collect();
        Self { kinds, gravity, flying: Vec::new(), random: Rng::new(), noises: Vec::new(), last_seen: 0 }
    }

    pub fn clear(&mut self) {
        self.flying.clear();
    }

    fn begin(&mut self, volley: &Volley) {
        let Some(kind) = self.kinds.get(volley.weapon).and_then(Option::as_ref) else { return };
        let (position, q) = (volley.root.position, volley.root.rotation);
        let turn = Quat::from_xyzw(q.x, q.y, q.z, q.w);
        let root = Affine3A::from_rotation_translation(turn, Vec3::from_array(position.to_array()));
        let world = kind.world(root, &volley.bullets);
        let emitters = kind.sparks.iter().map(|spark| {
            Emitter::new(spark.system.clone(), world[spark.node], spark.own_scale, self.gravity, self.random.u64(..))
        });
        let trails = kind.trails.iter().map(|(node, look)| Trail::new(look.clone(), world[*node].translation.into()));
        let (emitters, trails) = (emitters.collect(), trails.collect());
        let (id, kind, bullets) = (volley.id, volley.weapon, volley.bullets.clone());
        self.flying.push(Flying { volley: id, kind, root, bullets, emitters, trails });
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
            self.noises.push(Noise::Hit { weapon: burst.weapon as u8, after_seconds: burst.after_seconds });
            let flying = self.flying.iter_mut().find(|flying| flying.volley == burst.volley);
            if let Some((flying, kind)) = flying.zip(self.kinds[burst.weapon].as_ref()) {
                flying.burst(kind, burst.bullet);
            }
        }
        for flying in &mut self.flying {
            let Some(kind) = &self.kinds[flying.kind] else { continue };
            flying.step(kind, seconds);
        }
    }

    pub fn take_noises(&mut self) -> Vec<Noise> {
        std::mem::take(&mut self.noises)
    }

    fn each(&self) -> impl Iterator<Item = (&Kind, &Flying)> {
        self.flying.iter().filter_map(|flying| Some((self.kinds[flying.kind].as_ref()?, flying)))
    }

    pub fn models(&self) -> impl Iterator<Item = (Model, Affine3A)> {
        self.each().flat_map(|(_, flying)| {
            let bullets = flying.bullets.iter().enumerate().filter(|(_, bullet)| bullet.state != BulletState::Gone);
            bullets.map(|(flight, bullet)| {
                (Model::Shot { weapon: flying.kind as u8, flight: flight as u8 }, place(bullet))
            })
        })
    }

    pub fn emitters(&self) -> impl Iterator<Item = (usize, &Emitter)> {
        self.each().flat_map(|(kind, flying)| {
            let shown =
                move |spark: &Spark| kind.placed.shown[spark.node] && !kind.is_gone(spark.node, &flying.bullets);
            let sparks = kind.sparks.iter().zip(&flying.emitters).enumerate();
            sparks
                .filter(move |(_, (spark, _))| shown(spark))
                .map(|(index, (_, emitter))| (kind.first_spark + index, emitter))
        })
    }

    pub fn ribbons(&self) -> impl Iterator<Item = (usize, Outline)> {
        self.each().flat_map(|(kind, flying)| {
            let trails = kind.trails.iter().zip(&flying.trails);
            let shown = trails.filter(|((node, _), _)| !kind.is_gone(*node, &flying.bullets));
            shown.filter_map(|(_, trail)| Some((trail.material()?, trail.outline())))
        })
    }
}

impl Flying {
    fn burst(&mut self, kind: &Kind, bullet: usize) {
        let Some(burst) = kind.bursts[bullet] else { return };
        for (spark, emitter) in kind.sparks.iter().zip(&mut self.emitters) {
            if kind.is_under(spark.node, burst) {
                emitter.play();
            }
        }
    }

    fn step(&mut self, kind: &Kind, seconds: f32) {
        let world = kind.world(self.root, &self.bullets);
        for (spark, emitter) in kind.sparks.iter().zip(&mut self.emitters) {
            emitter.follow(world[spark.node]);
            emitter.step(seconds);
        }
        for ((node, _), trail) in kind.trails.iter().zip(&mut self.trails) {
            trail.step(seconds, world[*node].translation.into());
        }
    }
}

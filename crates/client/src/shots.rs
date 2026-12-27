use fastrand::Rng;
use glam::{Affine3A, EulerRot, Mat3A, Quat, Vec2, Vec3};
use sf_maps::draw::{Flight, ParticleSystem, Shot, TrailLook};

use crate::figure::Outline;
use crate::noises::Noise;
use crate::particles::Emitter;
use crate::place::{Placed, facing};
use crate::trail::Trail;
use crate::walls::{Struck, Walls};
use crate::weapons::Model;

const FIRST_PLAYER_LAYER: u8 = 8;
const STEP: f32 = 1.0 / 60.0;
const SECONDS_PER_MOVE: f32 = 0.0166;
const HARD_FRICTION: f32 = 0.01;
const SQUARE_FRICTION: f32 = 0.001;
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
    seconds: f32,
    flights: Vec<Flight>,
    bursts: Vec<Option<usize>>,
    parents: Vec<Option<usize>>,
    ends_with_a_hit: Vec<usize>,
    first_spark: usize,
    sparks: Vec<Spark>,
    trails: Vec<(usize, TrailLook)>,
}

#[derive(Clone, Copy, PartialEq)]
enum State {
    Flies,
    Sits { seconds_left: f32 },
    Gone,
}

struct Bullet {
    at: Vec3,
    last: Vec3,
    toward: Vec3,
    speed: f32,
    fall: f32,
    bounces: u32,
    spares_layer: Option<u8>,
    state: State,
    burst_turn: Option<Quat>,
}

struct Flying {
    kind: usize,
    root: Affine3A,
    age: f32,
    bullets: Vec<Bullet>,
    emitters: Vec<Emitter>,
    trails: Vec<Trail>,
}

pub struct Shots {
    kinds: Vec<Option<Kind>>,
    gravity: f32,
    flying: Vec<Flying>,
    owed: f32,
    random: Rng,
    noises: Vec<Noise>,
}

fn in_the_plane(toward: Vec3) -> Vec3 {
    Vec3::new(0.0, toward.y, toward.z).normalize_or(Vec3::Z)
}

fn turn_toward(toward: Vec3) -> Quat {
    facing(Vec2::new(toward.y, toward.z))
}

fn spread(toward: Vec3, degrees: f32, random: &mut Rng) -> Vec3 {
    let mut off = || (random.f32() * 2.0 - 1.0) * degrees.to_radians();
    let (y, x, z) = turn_toward(toward).to_euler(EulerRot::YXZ);
    in_the_plane(Quat::from_euler(EulerRot::YXZ, y + off(), x + off(), z + off()) * Vec3::Z)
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
            seconds: shot.seconds,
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
        bullet.state == State::Gone || (bullet.burst_turn.is_some() && ended())
    }

    fn world(&self, root: Affine3A, bullets: &[Bullet]) -> Vec<Affine3A> {
        self.placed.changed(|node, mut placed| {
            if node == 0 {
                placed = root * placed;
            }
            if let Some(index) = self.flights.iter().position(|flight| flight.node == node) {
                placed = bullets[index].place();
            }
            if let Some(turn) =
                self.bursts.iter().position(|burst| *burst == Some(node)).and_then(|index| bullets[index].burst_turn)
            {
                placed.matrix3 = Mat3A::from_quat(turn);
            }
            placed
        })
    }
}

impl Bullet {
    fn new(flight: &Flight, start: Affine3A, shooter: u8, random: &mut Rng) -> Self {
        let at = Vec3::new(0.0, start.translation.y, start.translation.z);
        let toward = in_the_plane(start.transform_vector3(Vec3::Z));
        Self {
            at,
            last: at,
            toward: if flight.spread_degrees > 0.0 { spread(toward, flight.spread_degrees, random) } else { toward },
            speed: flight.speed,
            fall: flight.fall_speed,
            bounces: flight.bounces,
            spares_layer: Some(FIRST_PLAYER_LAYER + shooter),
            state: State::Flies,
            burst_turn: None,
        }
    }

    fn place(&self) -> Affine3A {
        Affine3A::from_rotation_translation(turn_toward(self.toward), self.at)
    }

    /// After a bounce the next line starts behind the wall, where the bullet had already been moved to. The game does
    /// the same, and as it never hits a wall from inside, nothing comes of it.
    fn fly(&mut self, flight: &Flight, walls: &Walls) -> Option<Struck> {
        self.fall += flight.fall_acceleration * STEP;
        self.at += Vec3::NEG_Y * self.fall * STEP + self.toward * self.speed * SECONDS_PER_MOVE;
        self.speed -= flight.friction
            * if flight.hard_friction { self.speed * HARD_FRICTION } else { self.speed * self.speed * SQUARE_FRICTION };
        let from = std::mem::replace(&mut self.last, self.at);
        let struck = walls.first_hit(from, self.at, self.spares_layer)?;
        self.burst_turn = Some(turn_toward(struck.normal));
        if self.bounces > 0 {
            self.bounces -= 1;
            self.toward = in_the_plane(self.toward.reflect(struck.normal));
            self.spares_layer = None;
            self.at = struck.point;
        } else if !flight.never_stops {
            self.at = struck.point;
            self.state = State::Sits { seconds_left: flight.stays_after_a_hit };
        }
        Some(struck)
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
        Self { kinds, gravity, flying: Vec::new(), owed: 0.0, random: Rng::new(), noises: Vec::new() }
    }

    pub fn clear(&mut self) {
        self.flying.clear();
    }

    pub fn fire(&mut self, weapon: u8, shooter: u8, fired: Fired) {
        let index = usize::from(weapon);
        let Some(kind) = self.kinds.get(index).and_then(Option::as_ref).filter(|kind| !kind.flights.is_empty()) else {
            return;
        };
        let start = Vec3::new(0.0, fired.from.x, fired.from.y);
        let root = Affine3A::from_rotation_translation(facing(fired.toward), start);
        let mut bullet =
            |flight: &Flight| Bullet::new(flight, root * kind.placed.world[flight.node], shooter, &mut self.random);
        let bullets: Vec<Bullet> = kind.flights.iter().map(&mut bullet).collect();
        let world = kind.world(root, &bullets);
        let emitters = kind.sparks.iter().map(|spark| {
            Emitter::new(spark.system.clone(), world[spark.node], spark.own_scale, self.gravity, self.random.u64(..))
        });
        let trails = kind.trails.iter().map(|(node, look)| Trail::new(look.clone(), world[*node].translation.into()));
        let (emitters, trails) = (emitters.collect(), trails.collect());
        self.flying.push(Flying { kind: index, root, age: 0.0, bullets, emitters, trails });
    }

    pub fn step(&mut self, seconds: f32, walls: &Walls) {
        self.owed += seconds;
        while self.owed >= STEP {
            self.owed -= STEP;
            for flying in &mut self.flying {
                let Some(kind) = &self.kinds[flying.kind] else { continue };
                let hits = flying.fixed_step(kind, walls);
                let hit = Noise::Hit { weapon: flying.kind as u8, after_seconds: flying.age };
                self.noises.extend(std::iter::repeat_n(hit, hits));
            }
        }
        for flying in &mut self.flying {
            let Some(kind) = &self.kinds[flying.kind] else { continue };
            flying.step(kind, seconds);
        }
        let kinds = &self.kinds;
        self.flying.retain(|flying| {
            let seconds = kinds[flying.kind].as_ref().map_or(0.0, |kind| kind.seconds);
            flying.age < seconds && flying.bullets.iter().any(|bullet| bullet.state != State::Gone)
        });
    }

    pub fn take_noises(&mut self) -> Vec<Noise> {
        std::mem::take(&mut self.noises)
    }

    fn each(&self) -> impl Iterator<Item = (&Kind, &Flying)> {
        self.flying.iter().filter_map(|flying| Some((self.kinds[flying.kind].as_ref()?, flying)))
    }

    pub fn models(&self) -> impl Iterator<Item = (Model, Affine3A)> {
        self.each().flat_map(|(_, flying)| {
            let bullets = flying.bullets.iter().enumerate().filter(|(_, bullet)| bullet.state != State::Gone);
            bullets.map(|(flight, bullet)| {
                (Model::Shot { weapon: flying.kind as u8, flight: flight as u8 }, bullet.place())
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
    fn fixed_step(&mut self, kind: &Kind, walls: &Walls) -> usize {
        let mut hits = 0;
        for (index, flight) in kind.flights.iter().enumerate() {
            let bullet = &mut self.bullets[index];
            if bullet.state != State::Flies || bullet.fly(flight, walls).is_none() {
                continue;
            }
            hits += 1;
            let Some(burst) = kind.bursts[index] else { continue };
            for (spark, emitter) in kind.sparks.iter().zip(&mut self.emitters) {
                if kind.is_under(spark.node, burst) {
                    emitter.play();
                }
            }
        }
        hits
    }

    fn step(&mut self, kind: &Kind, seconds: f32) {
        self.age += seconds;
        for bullet in &mut self.bullets {
            if let State::Sits { seconds_left } = &mut bullet.state {
                *seconds_left -= seconds;
                if *seconds_left <= 0.0 {
                    bullet.state = State::Gone;
                }
            }
        }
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

#[cfg(test)]
mod tests {
    use glam::{Affine3A, Vec2, Vec3};
    use sf_maps::draw::{Flight, Node, Scene, Shot};
    use sf_maps::{Collider, Shape, Surface};

    use super::{Fired, STEP, Shots};
    use crate::place::Placed;
    use crate::walls::Walls;

    fn node(position: [f32; 3], colliders: Vec<Collider>) -> Node {
        Node {
            name: "Bullet".into(),
            parent: None,
            active: true,
            position,
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            scripts: vec![],
            network_index: None,
            weapon: None,
            layer: 0,
            colliders,
        }
    }

    fn wall_at(z: f32) -> Walls {
        let shape = Shape::Box { center: [0.0; 3], size: [1.0, 50.0, 1.0] };
        let collider =
            Collider { file_order: 0, shape, trigger: false, enabled: true, surface: Surface::default(), hazard: None };
        let scene = Scene { nodes: vec![node([0.0, 0.0, z], vec![collider])], ..Scene::default() };
        Walls::of(&scene, &Placed::of(&scene))
    }

    fn bullet() -> Flight {
        Flight {
            node: 0,
            speed: 80.0,
            friction: 0.0,
            hard_friction: false,
            spread_degrees: 0.0,
            passes_players: false,
            fall_acceleration: 0.0,
            fall_speed: 0.0,
            bounces: 0,
            never_stops: false,
            stays_after_a_hit: 0.5,
        }
    }

    fn fired(flight: Flight) -> Shots {
        let scene = Scene { nodes: vec![node([0.0; 3], vec![])], ..Scene::default() };
        let mut shots = Shots::new(&[Some(Shot { scene, flights: vec![flight], seconds: 5.0 })], -20.0);
        shots.fire(0, 0, Fired { from: Vec2::ZERO, toward: Vec2::Y });
        shots
    }

    fn only(shots: &Shots) -> Vec3 {
        let places: Vec<Affine3A> = shots.models().map(|(_, place)| place).collect();
        let [place] = places[..] else { panic!("{} bullets", places.len()) };
        place.translation.into()
    }

    fn step(shots: &mut Shots, times: usize, walls: &Walls) {
        for _ in 0..times {
            shots.step(STEP, walls);
        }
    }

    #[test]
    fn a_bullet_flies_as_fast_as_in_the_game_and_stays_where_it_hits() {
        let (mut shots, walls) = (fired(bullet()), wall_at(10.5));
        step(&mut shots, 3, &walls);
        assert!(only(&shots).abs_diff_eq(Vec3::Z * 3.0 * 0.0166 * 80.0, 1e-4), "{}", only(&shots));
        step(&mut shots, 20, &walls);
        assert!(only(&shots).abs_diff_eq(Vec3::Z * 10.0, 1e-4), "{}", only(&shots));
        step(&mut shots, 40, &walls);
        assert_eq!(shots.models().count(), 0, "it goes half a second after the hit");
    }

    #[test]
    fn a_bouncing_bullet_comes_back() {
        let (mut shots, walls) = (fired(Flight { bounces: 1, ..bullet() }), wall_at(5.5));
        step(&mut shots, 8, &walls);
        assert!(only(&shots).z < 0.0, "{}", only(&shots));
    }

    #[test]
    fn a_heavy_shot_falls_and_slows_down() {
        let mut shots = fired(Flight { fall_acceleration: 25.0, friction: 1.0, speed: 45.0, ..bullet() });
        step(&mut shots, 60, &Walls::default());
        let at = only(&shots);
        assert!((at.y + 12.5).abs() < 0.3 && at.z < 25.0 && at.z > 5.0, "{at}");
    }
}

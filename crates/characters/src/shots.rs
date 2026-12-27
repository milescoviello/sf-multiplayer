use sf_physics::casts::{Hit, direction, ray, thick_ray};
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::unity::{Local, Object, euler_degrees, from_euler_degrees, look_along};
use sf_physics::{BodyId, Scene, ShapeId};
use sf_stage::Stage;

use crate::anatomy::Limb;
use crate::fighter::{Brawl, Event, Means, Piece, PushKind};

const SECONDS_PER_MOVE: f32 = 0.0166;
const HARD_FRICTION: f32 = 0.01;
const SQUARE_FRICTION: f32 = 0.001;
const THICKNESS: f32 = 0.3;
const FORWARD: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };
const DOWN: Vec3 = Vec3 { x: 0.0, y: -1.0, z: 0.0 };

#[derive(Clone, Copy, Debug)]
pub struct Flight {
    pub starts_at: Transform,
    pub settings: sf_maps::draw::Flight,
}

#[derive(Clone, Debug)]
pub struct Shot {
    pub flights: Vec<Flight>,
    pub seconds: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BulletState {
    Flies,
    Sits { seconds_left: f32 },
    Gone,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bullet {
    pub at: Vec3,
    pub toward: Vec3,
    pub state: BulletState,
    pub burst_toward: Option<Vec3>,
    last: Vec3,
    speed: f32,
    fall: f32,
    bounces: u32,
    spares_layer: Option<u8>,
}

#[derive(Clone, Debug)]
pub struct Volley {
    pub id: u64,
    pub weapon: usize,
    pub shooter: usize,
    pub root: Transform,
    pub age: f32,
    pub bullets: Vec<Bullet>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Burst {
    pub volley: u64,
    pub weapon: usize,
    pub bullet: usize,
    pub after_seconds: f32,
    pub struck: Option<ShapeId>,
    pub impulse: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Facet {
    pub layer: u8,
    pub corners: [Vec3; 3],
}

impl Shot {
    pub fn of(shot: &sf_maps::draw::Shot) -> Self {
        let nodes = &shot.scene.nodes;
        let local = |node: usize| {
            let [x, y, z, w] = nodes[node].rotation;
            let (position, scale) = (Vec3::from_array(nodes[node].position), Vec3::from_array(nodes[node].scale));
            Local { position, rotation: Quat { x, y, z, w }, scale }
        };
        let place = |node: usize| {
            let above = std::iter::successors(nodes[node].parent, |parent| nodes[*parent].parent);
            Object::new(local(node), above.map(local)).place()
        };
        let flights = shot.flights.iter().map(|flight| Flight { starts_at: place(flight.node), settings: *flight });
        Self { flights: flights.collect(), seconds: shot.seconds }
    }
}

fn ray_facet([a, b, c]: [Vec3; 3], from: Vec3, along: Vec3, reach: f32) -> Option<Hit> {
    let (ab, ac) = (b - a, c - a);
    let normal = ab.cross(ac);
    let toward = -along.dot(normal);
    let away = from - a;
    let distance = away.dot(normal) / toward;
    let turned = away.cross(along);
    let shares = [ac.dot(turned) / toward, -ab.dot(turned) / toward];
    let inside = toward.abs() > f32::EPSILON && shares[0] >= 0.0 && shares[1] >= 0.0 && shares[0] + shares[1] <= 1.0;
    let facing = if toward > 0.0 { normal } else { -normal };
    let length = facing.magnitude();
    let is_hit = inside && distance > 0.0 && distance <= reach && length > 0.0;
    is_hit.then(|| Hit { distance, point: from + along * distance, normal: facing * (1.0 / length) })
}

fn in_the_plane(toward: Vec3) -> Vec3 {
    let flat = vec3(0.0, toward.y, toward.z);
    let length = flat.magnitude();
    if length > 0.0 { flat * (1.0 / length) } else { FORWARD }
}

fn scattered(toward: Vec3, degrees: f32, random: &mut fastrand::Rng) -> Vec3 {
    let mut off = |angle: f32| angle + (random.f32() * 2.0 - 1.0) * degrees;
    let Vec3 { x, y, z } = euler_degrees(look_along(toward));
    in_the_plane(from_euler_degrees([off(x), off(y), off(z)]).rotate(FORWARD))
}

struct Way {
    from: Vec3,
    along: Vec3,
    reach: f32,
}

impl Bullet {
    fn new(flight: &Flight, root: &Transform, shooter_layer: u8, random: &mut fastrand::Rng) -> Self {
        let Transform { position, rotation } = root.child(&flight.starts_at);
        let at = vec3(0.0, position.y, position.z);
        let (toward, settings) = (in_the_plane(rotation.rotate(FORWARD)), &flight.settings);
        let spreads = settings.spread_degrees > 0.0;
        Self {
            at,
            last: at,
            toward: if spreads { scattered(toward, settings.spread_degrees, random) } else { toward },
            speed: settings.speed,
            fall: settings.fall_speed,
            bounces: settings.bounces,
            spares_layer: Some(shooter_layer),
            state: BulletState::Flies,
            burst_toward: None,
        }
    }

    /// After a bounce the next line starts behind the wall, where the bullet had already been moved to. The game does
    /// the same, and as it never hits a wall from inside, nothing comes of it.
    fn advance(&mut self, flight: &sf_maps::draw::Flight, seconds: f32) -> Way {
        self.fall += flight.fall_acceleration * seconds;
        self.at += DOWN * self.fall * seconds + self.toward * self.speed * SECONDS_PER_MOVE;
        self.speed -= flight.friction
            * if flight.hard_friction { self.speed * HARD_FRICTION } else { self.speed * self.speed * SQUARE_FRICTION };
        let from = std::mem::replace(&mut self.last, self.at);
        Way { from, along: direction(self.at - from), reach: (self.at - from).magnitude() }
    }

    fn travels(&self, flight: &sf_maps::draw::Flight) -> Vec3 {
        if flight.fall_acceleration == 0.0 && flight.fall_speed == 0.0 {
            return self.toward;
        }
        in_the_plane(self.toward * self.speed + DOWN * self.fall)
    }

    fn bounce(&mut self, hit: &Hit) {
        self.bounces -= 1;
        self.toward = in_the_plane(self.toward - hit.normal * (2.0 * self.toward.dot(hit.normal)));
        self.spares_layer = None;
        self.at = hit.point;
        self.burst_toward = Some(hit.normal);
    }

    fn end(&mut self, flight: &sf_maps::draw::Flight, hit: &Hit) {
        self.burst_toward = Some(hit.normal);
        if !flight.never_stops {
            self.at = hit.point;
            self.state = BulletState::Sits { seconds_left: flight.stays_after_a_hit };
        }
    }
}

impl Volley {
    fn damage_share(&self, flight: &sf_maps::draw::Flight) -> f32 {
        const BEFORE_IT_GROWS: f32 = 0.1;
        if flight.full_damage_after == 0.0 {
            1.0
        } else if !flight.grows_at_once {
            (self.age / flight.full_damage_after).clamp(0.0, 1.0)
        } else if self.age > flight.full_damage_after {
            1.0
        } else {
            BEFORE_IT_GROWS
        }
    }
}

struct Impact<'a> {
    flight: &'a sf_maps::draw::Flight,
    travels: Vec3,
    toward: Vec3,
    strength: f32,
    hit: Hit,
}

impl Brawl {
    pub fn fire(&mut self, shooter: usize, weapon: usize, from: Vec3, toward: Vec3) -> Option<u64> {
        let shot = self.anatomy.armory.get(weapon)?.shot.as_ref()?;
        let root = Transform { position: from, rotation: look_along(toward) };
        let layer = self.fighters[shooter].layer;
        let bullets = shot.flights.iter().map(|flight| Bullet::new(flight, &root, layer, &mut self.random)).collect();
        self.volleys_fired += 1;
        let id = self.volleys_fired;
        self.volleys.push(Volley { id, weapon, shooter, root, age: 0.0, bullets });
        Some(id)
    }

    fn first_hit(
        &self,
        scene: &Scene,
        way: &Way,
        bullet: &Bullet,
        passes_players: bool,
    ) -> Option<(Option<ShapeId>, Hit)> {
        let Way { from, along, reach } = *way;
        let is_met = |layer: u8| Some(layer) != bullet.spares_layer;
        let is_player = |found: &(Option<ShapeId>, Hit)| {
            let body = found.0.and_then(|shape| scene.shapes[shape].body);
            passes_players && body.is_some_and(|body| self.owners.contains_key(&body))
        };
        let nearest =
            |one: &(Option<ShapeId>, Hit), other: &(Option<ShapeId>, Hit)| one.1.distance.total_cmp(&other.1.distance);
        let shapes =
            scene.nearest(|shape, place| is_met(shape.layer).then(|| ray(&shape.form, place, from, along, reach))?);
        let facets = self.facets.iter().filter(|facet| is_met(facet.layer));
        let facets = facets.filter_map(|facet| Some((None, ray_facet(facet.corners, from, along, reach)?)));
        let thin = facets.chain(shapes.map(|(shape, hit)| (Some(shape), hit))).min_by(nearest);
        thin.filter(|found| !is_player(found)).or_else(|| {
            let thick = scene.nearest(|shape, place| {
                is_met(shape.layer).then(|| thick_ray(&shape.form, place, from, along, reach, THICKNESS))?
            });
            thick.map(|(shape, hit)| (Some(shape), hit)).filter(|found| !is_player(found))
        })
    }

    pub(crate) fn fly(&mut self, stage: &mut Stage) {
        let seconds = stage.scene.settings.step_seconds;
        let armory = self.anatomy.armory.clone();
        for mut volley in std::mem::take(&mut self.volleys) {
            let flights = armory[volley.weapon].shot.iter().flat_map(|shot| &shot.flights);
            for (index, flight) in flights.enumerate() {
                let mut bullet = volley.bullets[index];
                if bullet.state == BulletState::Flies {
                    self.fly_on(stage, &volley, index, &mut bullet, &flight.settings, seconds);
                }
                volley.bullets[index] = bullet;
            }
            self.volleys.push(volley);
        }
    }

    fn fly_on(
        &mut self,
        stage: &mut Stage,
        volley: &Volley,
        index: usize,
        bullet: &mut Bullet,
        flight: &sf_maps::draw::Flight,
        seconds: f32,
    ) {
        let way = bullet.advance(flight, seconds);
        let Some((shape, hit)) = self.first_hit(&stage.scene, &way, bullet, flight.passes_players) else { return };
        let body = shape.and_then(|shape| stage.scene.shapes[shape].body);
        let struck = body.and_then(|body| self.owners.get(&body).copied());
        let (travels, strength) = (bullet.travels(flight), volley.damage_share(flight));
        let impact = Impact { flight, travels, toward: bullet.toward, strength, hit };
        let mut impulse = travels * flight.force;
        if let Some((target, piece)) = struck {
            if self.turns_it_back(target, travels) {
                let blocker = &self.fighters[target];
                (bullet.toward, bullet.spares_layer, bullet.fall) = (blocker.aim.forward, Some(blocker.layer), 0.0);
                self.fighters[volley.shooter].events.push(Event::Deflected { target });
                return;
            }
            self.bullet_hits(&mut stage.scene, volley.shooter, (target, piece), &impact);
            bullet.end(flight, &hit);
        } else {
            if let Some(body) = body.filter(|body| !stage.scene.bodies[*body].is_kinematic) {
                let heft = weight(&stage.scene, body);
                impulse *= heft;
                if bullet.bounces == 0 {
                    push(&mut stage.scene, body, impulse * (heft * strength));
                }
            }
            if bullet.bounces > 0 { bullet.bounce(&hit) } else { bullet.end(flight, &hit) }
        }
        let (volley, weapon, after_seconds) = (volley.id, volley.weapon, volley.age);
        self.bursts.push(Burst { volley, weapon, bullet: index, after_seconds, struck: shape, impulse });
    }

    fn turns_it_back(&self, target: usize, travels: Vec3) -> bool {
        const FRESH: f32 = 0.3;
        let block = &self.fighters[target].block;
        block.is_up && block.since_start < FRESH && self.fighters[target].guards_against(travels)
    }

    fn bullet_hits(&mut self, scene: &mut Scene, by: usize, (target, piece): (usize, Piece), impact: &Impact) {
        const MOST_DAMAGE: f32 = 101.0;
        if self.fighters[by].is_moved_elsewhere() {
            return;
        }
        let Impact { flight, travels, toward, strength, hit } = *impact;
        let damage = (flight.damage * strength).clamp(0.0, MOST_DAMAGE);
        let force = travels * flight.force;
        let body = match piece {
            Piece::Limb(limb) => {
                let softness = self.anatomy.softness[limb as usize];
                self.wound(by, target, damage * softness, Means::Shot, Some((hit.point, toward)));
                Some(self.fighters[target].bodies[limb as usize])
            }
            Piece::Weapon => {
                if !self.fighters[target].is_moved_elsewhere() {
                    self.fighters[target].hurt_the_weapon(damage);
                }
                self.fighters[target].held.as_ref().map(crate::Held::body)
            }
        };
        if let Some(body) = body {
            push(scene, body, force * weight(scene, body) * strength);
        }
        let torso = self.fighters[target].bodies[Limb::Torso as usize];
        push(scene, torso, toward * flight.torso_force * strength);
        let told = match piece {
            Piece::Limb(limb) => Some(limb),
            Piece::Weapon => None,
        };
        let kind = PushKind::Impulse;
        for limb in told.into_iter().chain((flight.torso_force != 0.0).then_some(Limb::Torso)) {
            self.fighters[by].events.push(Event::Pushed { fighter: target, limb, force, kind });
        }
    }

    pub(crate) fn pass_the_shots(&mut self, seconds: f32) {
        for volley in &mut self.volleys {
            volley.age += seconds;
            for bullet in &mut volley.bullets {
                if let BulletState::Sits { seconds_left } = &mut bullet.state {
                    *seconds_left -= seconds;
                    if *seconds_left <= 0.0 {
                        bullet.state = BulletState::Gone;
                    }
                }
            }
        }
        let armory = &self.anatomy.armory;
        self.volleys.retain(|volley| {
            let seconds = armory[volley.weapon].shot.as_ref().map_or(0.0, |shot| shot.seconds);
            volley.age < seconds && volley.bullets.iter().any(|bullet| bullet.state != BulletState::Gone)
        });
    }
}

fn weight(scene: &Scene, body: BodyId) -> f32 {
    (1.0 / scene.bodies[body].inverse_mass / 100.0).clamp(0.01, 1.0)
}

fn push(scene: &mut Scene, body: BodyId, impulse: Vec3) {
    let body = &mut scene.bodies[body];
    body.kick += impulse * body.inverse_mass;
    body.sleep.disturb();
}

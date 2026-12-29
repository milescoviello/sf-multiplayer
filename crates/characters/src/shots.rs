use serde::{Deserialize, Serialize};
use sf_maps::{Call, CallAction, DelayedSpawn, Explosion, Faces, Node, Part, Shake, Tree};
use sf_physics::casts::Hit;
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::script::turn_vector;
use sf_physics::unity::{Local, Object, euler_degrees, from_euler_degrees, look_along, stored_rotation};
use sf_physics::{BodyId, Scene, ShapeId};
use sf_stage::Stage;

use crate::devices::{Source, Stuck, shakes};
use crate::fighter::{Brawl, Event};
use crate::gravity::Gravity;
use crate::projectile_bounce::ProjectileBounce;
use crate::projectile_collision::ProjectileCollision;
use crate::ray_cast_forward::RayCastForward;

pub(crate) const MOST_DAMAGE: f32 = 101.0;
const FORWARD: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Flight {
    pub own_and_parents: Vec<Local>,
    pub settings: sf_maps::draw::Flight,
    pub on_hit: OnHit,
    pub lasts_seconds: f32,
    pub opens_after: Option<(f32, Opening)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Opening {
    pub makes: usize,
    pub rotation: Option<Quat>,
    pub spares_its_maker: bool,
}

impl Opening {
    fn called_by(calls: &[Call], tree: &Tree) -> Option<Self> {
        let call = calls.iter().find(|call| call.action == CallAction::Spawn)?;
        tree.nodes.get(call.node as usize)?.parts.iter().find_map(|part| match part {
            Part::DelayedSpawn(DelayedSpawn { makes: Some(makes), turned, spares_its_maker, .. }) => Some(Self {
                makes: usize::from(*makes),
                rotation: turned.map(from_euler_degrees),
                spares_its_maker: *spares_its_maker,
            }),
            _ => None,
        })
    }
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct OnHit {
    pub makes: Option<usize>,
    pub faces: Faces,
    pub sticks: Option<usize>,
    pub explodes: Option<Explosion>,
    pub shakes: Option<Shake>,
    pub opens: Option<Opening>,
}

impl OnHit {
    fn of(node: usize, tree: &Tree) -> Self {
        let mut found = Self::default();
        for part in &tree.nodes[node].parts {
            match part {
                Part::Impact(impact) => {
                    found.makes = impact.makes.map(usize::from);
                    found.faces = impact.faces;
                    found.opens = Opening::called_by(&impact.calls, tree);
                    let explodes = impact.calls.iter().find(|call| call.action == CallAction::Explode);
                    let shakes = impact.calls.iter().filter(|call| call.action == CallAction::Shake);
                    let mut shakes = shakes.flat_map(|call| &tree.nodes[call.node as usize].parts);
                    found.shakes = shakes.find_map(|part| match part {
                        Part::ShakesTheCamera(shake) => Some(*shake),
                        _ => None,
                    });
                    found.explodes = explodes.and_then(|call| {
                        tree.nodes[call.node as usize].parts.iter().find_map(|part| match part {
                            Part::Explosion(explosion) => Some(*explosion),
                            _ => None,
                        })
                    });
                }
                Part::Sticks { makes } => found.sticks = Some(usize::from(*makes)),
                _ => {}
            }
        }
        found
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Shot {
    pub flights: Vec<Flight>,
    pub seconds: f32,
    pub(crate) shakes_at_start: Vec<(Transform, Shake)>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum BulletState {
    Flies,
    Sits { seconds_left: f32, has_just_hit: bool },
    Gone,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Bullet {
    pub at: Vec3,
    pub turn: Quat,
    pub state: BulletState,
    pub burst_toward: Option<Vec3>,
    pub collision: ProjectileCollision,
    pub(crate) index: usize,
    pub(crate) forward: RayCastForward,
    pub(crate) bounce: Option<ProjectileBounce>,
    pub(crate) gravity: Option<Gravity>,
    seconds_left: f32,
    timed: f32,
}

#[derive(Clone, Debug)]
pub struct Volley {
    pub id: u64,
    pub source: Source,
    pub shooter: Option<usize>,
    pub root: Transform,
    pub age: f32,
    seconds_left: f32,
    pub bullets: Vec<Bullet>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Burst {
    pub volley: u64,
    pub source: Source,
    pub bullet: usize,
    pub after_seconds: f32,
    pub struck: Option<ShapeId>,
    pub force_added: Option<Vec3>,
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
        let own_and_parents =
            |node: usize| std::iter::successors(Some(node), |node| nodes[*node].parent).map(local).collect();
        let flights = shot.flights.iter().map(|flight| Flight {
            own_and_parents: own_and_parents(flight.node),
            settings: *flight,
            on_hit: OnHit::default(),
            lasts_seconds: f32::MAX,
            opens_after: None,
        });
        Self { flights: flights.collect(), seconds: shot.seconds, shakes_at_start: vec![] }
    }

    pub(crate) fn act_as(&mut self, tree: &Tree) {
        let is_bullet = |node: &usize| tree.nodes[*node].parts.iter().any(|part| matches!(part, Part::Impact(_)));
        for (flight, node) in self.flights.iter_mut().zip((0..tree.nodes.len()).filter(is_bullet)) {
            flight.on_hit = OnHit::of(node, tree);
            for part in &tree.nodes[node].parts {
                match part {
                    Part::RemoveAfter { seconds } => flight.lasts_seconds = *seconds,
                    Part::TimeEvent { seconds, calls, .. } => {
                        flight.opens_after = Opening::called_by(calls, tree).map(|opening| (*seconds, opening));
                    }
                    _ => {}
                }
            }
        }
        let at_start = |node: usize| {
            shakes(tree, node).filter(|shake| shake.at_start).map(move |shake| (place_in(tree, node), *shake))
        };
        self.shakes_at_start = (0..tree.nodes.len()).flat_map(at_start).collect();
    }
}

fn place_in(tree: &Tree, node: usize) -> Transform {
    let above = std::iter::successors(Some(node), |node| tree.nodes[*node].parent.map(|parent| parent as usize));
    let locals = above.filter(|node| tree.nodes[*node].parent.is_some()).map(|node| {
        let Node { position, rotation: [x, y, z, w], scale, .. } = &tree.nodes[node];
        let (position, scale) = (Vec3::from_array(*position), Vec3::from_array(*scale));
        Local { position, rotation: Quat { x: *x, y: *y, z: *z, w: *w }, scale }
    });
    let mut locals = locals.collect::<Vec<_>>().into_iter();
    locals.next().map_or(Transform::IDENTITY, |own| Object::new(own, locals).place())
}

impl Facet {
    pub(crate) fn meets(&self, from: Vec3, along: Vec3, reach: f32) -> Option<Hit> {
        ray_facet(self.corners, from, along, reach)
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

/// Unity keeps the place of a pellet relative to the shot that holds it, so everything a script writes comes back with
/// other last bits.
pub(crate) struct Holder(Object);

impl Holder {
    pub(crate) fn new(flight: &Flight, root: &Transform) -> Self {
        let mut above = flight.own_and_parents.iter().skip(1).copied().collect::<Vec<_>>();
        if let Some(shot) = above.last_mut() {
            (shot.position, shot.rotation) = (root.position, root.rotation);
        }
        let mut above = above.into_iter();
        Self(above.next().map_or_else(Object::world, |nearest| Object::new(nearest, above)))
    }

    pub(crate) fn moved(&self, position: Vec3) -> Vec3 {
        self.0.point(self.0.inverse_point(position))
    }

    pub(crate) fn turned(&self, rotation: Quat) -> Quat {
        self.0.kept(&Transform { position: Vec3::ZERO, rotation }).rotation
    }

    pub(crate) fn levelled(&self, turn: Quat) -> Quat {
        let Vec3 { y, z, .. } = turn_vector(turn, FORWARD);
        self.turned(look_along(vec3(0.0, y, z)))
    }
}

impl Bullet {
    pub(crate) fn new(index: usize, flight: &Flight, root: &Transform, mask: u32, random: &mut fastrand::Rng) -> Self {
        let holder = Holder::new(flight, root);
        let is_held = flight.own_and_parents.len() > 1;
        let mut place = if is_held { holder.0.holding(flight.own_and_parents[0]).place() } else { *root };
        let settings = &flight.settings;
        if let Some(distance) = settings.starts_ahead {
            place.position = holder.moved(place.position + turn_vector(place.rotation, FORWARD) * distance);
        }
        let own = sf_maps::draw::RayCastForward { mask, ..settings.forward };
        let forward = RayCastForward::start(own, &mut place, &holder, random);
        Self {
            at: place.position,
            turn: place.rotation,
            state: BulletState::Flies,
            burst_toward: None,
            index,
            forward,
            collision: ProjectileCollision::new(settings.collision),
            bounce: settings.bounce.map(ProjectileBounce::new),
            gravity: settings.gravity.map(Gravity::new),
            seconds_left: flight.lasts_seconds,
            timed: 0.0,
        }
    }

    pub fn toward(&self) -> Vec3 {
        turn_vector(self.turn, FORWARD)
    }
}

impl Brawl {
    pub fn fire(&mut self, stage: &mut Stage, shooter: usize, weapon: usize, from: Vec3, toward: Vec3) -> Option<u64> {
        let root = Transform { position: vec3(0.0, from.y, from.z), rotation: stored_rotation(look_along(toward)) };
        let shot = self.anatomy.armory.get(weapon)?.shot.as_ref();
        if shot.is_some_and(|shot| !shot.flights.is_empty()) {
            self.fire_bullets(&stage.scene, Source::Shot(weapon), root, (Some(shooter), Some(shooter)));
            return None;
        }
        self.make_from(stage, Source::Shot(weapon), (from, root), Some(shooter), None)
    }

    fn shot_of(&self, source: Source) -> Option<&Shot> {
        match source {
            Source::Shot(weapon) => self.anatomy.armory.get(weapon)?.shot.as_ref(),
            Source::Effect(effect) => self.anatomy.bursts.get(effect),
            Source::Spawned(_) => None,
        }
    }

    pub(crate) fn fire_bullets(
        &mut self,
        scene: &Scene,
        source: Source,
        root: Transform,
        (shooter, spared): (Option<usize>, Option<usize>),
    ) -> bool {
        let spared = spared.map(|spared| self.fighters[spared].layer);
        let mut random = self.random.clone();
        let bullets = self.shot_of(source).map(|shot| {
            let mask = |flight: &Flight| spared.map_or(flight.settings.forward.mask, |layer| !(1 << (layer % 32)));
            let flights = shot.flights.iter().enumerate();
            flights.map(|(index, flight)| Bullet::new(index, flight, &root, mask(flight), &mut random)).collect()
        });
        self.random = random;
        let charge = match source {
            Source::Shot(weapon) => self.anatomy.armory[weapon].settings.charge,
            _ => 1.0,
        };
        let Some(mut bullets) = bullets.filter(|bullets: &Vec<Bullet>| !bullets.is_empty()) else { return false };
        for bullet in &mut bullets {
            bullet.forward.speed *= charge;
            bullet.collision.own.damage *= charge;
            bullet.collision.own.force *= charge;
        }
        let shot = self.shot_of(source);
        let seconds_left = shot.map_or(0.0, |shot| shot.seconds);
        let shakes = shot.map(|shot| shot.shakes_at_start.clone()).unwrap_or_default();
        for (place, shake) in shakes {
            self.shake_at_start(scene, &shake, &Object::alone(&root.child(&place)));
        }
        self.volleys_fired += 1;
        self.volleys.push(Volley { id: self.volleys_fired, source, shooter, root, age: 0.0, seconds_left, bullets });
        true
    }

    pub(crate) fn fly(&mut self, stage: &mut Stage) {
        for mut volley in std::mem::take(&mut self.volleys) {
            let flights = self.shot_of(volley.source).map_or_else(Vec::new, |shot| shot.flights.clone());
            for (index, flight) in flights.iter().enumerate() {
                let mut bullet = volley.bullets[index];
                if bullet.state == BulletState::Flies {
                    RayCastForward::fixed_update(self, stage, &volley, &mut bullet, flight);
                }
                volley.bullets[index] = bullet;
            }
            self.volleys.push(volley);
        }
    }

    pub(crate) fn invoke_the_hit_event(&mut self, stage: &mut Stage, volley: &Volley, bullet: &Bullet, on_hit: &OnHit) {
        if let Some(shake) = on_hit.shakes.filter(|shake| volley.age >= shake.after_seconds) {
            self.shake_by(&shake, &Object::alone(&Transform { position: bullet.at, rotation: bullet.turn }));
        }
        if let Some(opening) = on_hit.opens {
            self.open(stage, &opening, bullet, volley.shooter);
        }
        if let Some(explosion) = on_hit.explodes {
            self.blast(stage, bullet.at, &explosion, None, None);
        }
    }

    fn open(&mut self, stage: &mut Stage, opening: &Opening, bullet: &Bullet, shooter: Option<usize>) {
        let place = Transform { position: bullet.at, rotation: opening.rotation.unwrap_or(bullet.turn) };
        let source = Source::Effect(opening.makes);
        if !self.fire_bullets(&stage.scene, source, place, (None, shooter.filter(|_| opening.spares_its_maker))) {
            self.make(stage, source, place, None);
        }
    }

    pub(crate) fn leave_what_a_hit_makes(
        &mut self,
        stage: &mut Stage,
        body: Option<BodyId>,
        (shooter, bullet): (Option<usize>, &Bullet),
        on_hit: &OnHit,
    ) {
        let normal = bullet.burst_toward.unwrap_or(FORWARD);
        let turn = if on_hit.faces == Faces::AwayFromTheWall { look_along(normal) } else { bullet.turn };
        let place = Transform { position: bullet.at, rotation: stored_rotation(turn) };
        if let Some(effect) = on_hit.makes {
            let turn = if on_hit.faces == Faces::Nowhere { Quat::IDENTITY } else { place.rotation };
            let place = Transform { rotation: turn, ..place };
            match self.shared_twin(effect).filter(|_| !self.makes_shared_things) {
                Some(spawnable) => self.ask_for(spawnable, &place, shooter),
                None => {
                    self.make(stage, Source::Effect(effect), place, None);
                }
            }
        }
        if let Some(effect) = on_hit.sticks {
            let holder = body.and_then(|body| self.object_of(&stage.scene, body)).unwrap_or_else(Object::world);
            let within = holder.local(&place, vec3(1.0, 1.0, 1.0));
            let stuck = Stuck { body, place: within, by: shooter, has_begun_to_push: false };
            self.make_from(stage, Source::Effect(effect), (place.position, place), None, Some(stuck));
        }
    }

    /// Online a black hole comes from the server, for everyone at once.
    fn shared_twin(&self, effect: usize) -> Option<usize> {
        let makes = &self.anatomy.makes;
        let own = makes.effects.get(effect)?;
        let mut parts = own.nodes.iter().flat_map(|node| &node.parts);
        parts.find(|part| matches!(part, Part::BlackHole))?;
        makes.spawnables.iter().position(|spawnable| spawnable.name == own.name)
    }

    fn ask_for(&mut self, spawnable: usize, place: &Transform, shooter: Option<usize>) {
        if let Some(shooter) =
            shooter.map(|shooter| &mut self.fighters[shooter]).filter(|own| !own.is_moved_elsewhere())
        {
            let degrees = euler_degrees(place.rotation);
            shooter.events.push(Event::Opened { spawnable, at: place.position, degrees });
        }
    }

    pub(crate) fn pass_the_shots(&mut self, stage: &mut Stage, seconds: f32) {
        const LONGEST: f32 = 0.02;
        const SHORTEST_WAIT: f32 = 0.001;
        let mut opened = Vec::new();
        for mut volley in std::mem::take(&mut self.volleys) {
            volley.age += seconds;
            let shot = self.shot_of(volley.source);
            let flights = shot.iter().flat_map(|shot| &shot.flights);
            for (bullet, flight) in volley.bullets.iter_mut().zip(flights) {
                bullet.collision.update(seconds);
                if let Some(gravity) = &mut bullet.gravity {
                    gravity.update(&mut bullet.at, &Holder::new(flight, &volley.root), seconds);
                }
            }
            let flights = shot.iter().flat_map(|shot| &shot.flights);
            for (bullet, flight) in volley.bullets.iter_mut().zip(flights) {
                if bullet.state == BulletState::Gone {
                    continue;
                }
                if let BulletState::Sits { seconds_left, has_just_hit } = &mut bullet.state
                    && !std::mem::take(has_just_hit)
                {
                    *seconds_left -= seconds;
                    if *seconds_left < SHORTEST_WAIT {
                        bullet.state = BulletState::Gone;
                    }
                }
                bullet.seconds_left -= seconds;
                bullet.timed += seconds.min(LONGEST);
                if let Some((_, opening)) = flight.opens_after.filter(|(after, _)| bullet.timed > *after) {
                    opened.push((opening, *bullet, volley.shooter));
                    bullet.state = BulletState::Gone;
                }
                if bullet.seconds_left < 0.0 {
                    bullet.state = BulletState::Gone;
                }
            }
            volley.seconds_left -= seconds;
            if volley.seconds_left >= 0.0 && volley.bullets.iter().any(|bullet| bullet.state != BulletState::Gone) {
                self.volleys.push(volley);
            }
        }
        for (opening, bullet, shooter) in opened {
            self.open(stage, &opening, &bullet, shooter);
        }
    }
}

use serde::{Deserialize, Serialize};
use sf_maps::{Call, CallAction, DelayedSpawn, Explosion, Faces, Node, Part, Shake, Tree};
use sf_physics::casts::{self, Hit};
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::script::{direction, dot, length, turn_vector};
use sf_physics::unity::{Local, Object, euler_degrees, from_euler_degrees, look_along, stored_rotation};
use sf_physics::{BodyId, Cast, Push, Scene, ShapeId};
use sf_stage::Stage;

use crate::anatomy::Limb;
use crate::devices::{Source, Stuck, shakes};
use crate::fighter::{Brawl, Event, Means, Piece, PushKind};

const SECONDS_PER_MOVE: f32 = 0.0166;
const WEAK: f32 = 15.0;
const HARD_FRICTION: f32 = 0.01;
const SQUARE_FRICTION: f32 = 0.001;
const THICKNESS: f32 = 0.3;
pub(crate) const MOST_DAMAGE: f32 = 101.0;
const FORWARD: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };
const DOWN: Vec3 = Vec3 { x: 0.0, y: -1.0, z: 0.0 };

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
    last: Vec3,
    speed: f32,
    fall: f32,
    bounces: u32,
    meets_layers: u32,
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
    age_before_this_frame: Option<f32>,
    seconds_left: f32,
    charge: f32,
    pub bullets: Vec<Bullet>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Burst {
    pub volley: u64,
    pub source: Source,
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

fn scattered(turn: Quat, degrees: f32, random: &mut fastrand::Rng) -> Quat {
    let mut off = |angle: f32| angle + (random.f32() * 2.0 - 1.0) * degrees;
    let Vec3 { x, y, z } = euler_degrees(turn);
    from_euler_degrees([off(x), off(y), off(z)])
}

struct Way {
    from: Vec3,
    along: Vec3,
    reach: f32,
}

/// Unity keeps the place of a pellet relative to the shot that holds it, so everything a script writes comes back with
/// other last bits.
struct Holder(Object);

impl Holder {
    fn new(flight: &Flight, root: &Transform) -> Self {
        let mut above = flight.own_and_parents.iter().skip(1).copied().collect::<Vec<_>>();
        if let Some(shot) = above.last_mut() {
            (shot.position, shot.rotation) = (root.position, root.rotation);
        }
        let mut above = above.into_iter();
        Self(above.next().map_or_else(Object::world, |nearest| Object::new(nearest, above)))
    }

    fn moved(&self, position: Vec3) -> Vec3 {
        self.0.point(self.0.inverse_point(position))
    }

    fn turned(&self, rotation: Quat) -> Quat {
        self.0.kept(&Transform { position: Vec3::ZERO, rotation }).rotation
    }

    fn levelled(&self, turn: Quat) -> Quat {
        let Vec3 { y, z, .. } = turn_vector(turn, FORWARD);
        self.turned(look_along(vec3(0.0, y, z)))
    }
}

fn falls(flight: &sf_maps::draw::Flight) -> bool {
    flight.fall_acceleration != 0.0 || flight.fall_speed != 0.0
}

impl Bullet {
    fn new(flight: &Flight, root: &Transform, meets_layers: u32, random: &mut fastrand::Rng) -> Self {
        let holder = Holder::new(flight, root);
        let is_held = flight.own_and_parents.len() > 1;
        let Transform { position, rotation } =
            if is_held { holder.0.holding(flight.own_and_parents[0]).place() } else { *root };
        let settings = &flight.settings;
        let ahead = |distance: f32| holder.moved(position + turn_vector(rotation, FORWARD) * distance);
        let position = settings.starts_ahead.map_or(position, ahead);
        let at = holder.moved(vec3(0.0, position.y, position.z));
        let turn = if settings.keeps_its_rotation {
            rotation
        } else {
            holder.levelled(holder.turned(scattered(rotation, settings.spread_degrees, random)))
        };
        Self {
            at,
            last: at,
            turn,
            speed: settings.speed,
            fall: settings.fall_speed,
            bounces: settings.bounces,
            meets_layers,
            state: BulletState::Flies,
            burst_toward: None,
            seconds_left: flight.lasts_seconds,
            timed: 0.0,
        }
    }

    /// After a bounce the next line starts behind the wall, where the bullet had already been moved to. The game does
    /// the same, and as it never hits a wall from inside, nothing comes of it.
    fn advance(&mut self, flight: &sf_maps::draw::Flight, holder: &Holder) -> Way {
        if !flight.keeps_its_rotation {
            self.turn = holder.levelled(self.turn);
        }
        self.at = holder.moved(self.at + self.toward() * (SECONDS_PER_MOVE * self.speed));
        let [speed, friction] = [self.speed, flight.friction].map(f64::from);
        let lost = if flight.hard_friction {
            speed * f64::from(HARD_FRICTION) * friction
        } else {
            f64::from((speed * speed) as f32) * f64::from(SQUARE_FRICTION) * friction
        };
        self.speed = (speed - lost) as f32;
        let from = std::mem::replace(&mut self.last, self.at);
        Way { from, along: casts::direction(self.at - from), reach: length(self.at - from) }
    }

    fn fall(&mut self, flight: &sf_maps::draw::Flight, holder: &Holder, seconds: f32) {
        self.fall += flight.fall_acceleration * seconds;
        self.at = holder.moved(self.at + DOWN * self.fall * seconds);
    }

    pub fn toward(&self) -> Vec3 {
        turn_vector(self.turn, FORWARD)
    }

    fn travels(&self, flight: &sf_maps::draw::Flight) -> Vec3 {
        if !falls(flight) {
            return self.toward();
        }
        direction(self.toward() * self.speed + DOWN * self.fall)
    }

    fn bounce(&mut self, hit: &Hit, holder: &Holder) {
        self.bounces -= 1;
        let toward = self.toward();
        let back = hit.normal * (-2.0 * dot(hit.normal, toward)) + toward;
        self.turn = holder.levelled(holder.turned(look_along(back)));
        self.meets_layers = u32::MAX;
        self.at = holder.moved(hit.point);
        self.burst_toward = Some(hit.normal);
    }

    fn end(&mut self, flight: &sf_maps::draw::Flight, hit: &Hit, holder: &Holder) {
        self.burst_toward = Some(hit.normal);
        if !flight.never_stops {
            self.at = holder.moved(hit.point);
            self.state = BulletState::Sits { seconds_left: flight.stays_after_a_hit, has_just_hit: true };
        }
        self.vanish_if_it_does(flight);
    }

    /// The game takes away every object with sparks at a hit, and for some bullets that is the bullet itself.
    fn vanish_if_it_does(&mut self, flight: &sf_maps::draw::Flight) {
        if flight.vanishes_when_it_hits {
            self.state = BulletState::Sits { seconds_left: 0.0, has_just_hit: false };
        }
    }
}

impl Volley {
    /// The game works out the share in each frame before it lets the bullet age, and starts with a full share.
    fn damage_share(&self, flight: &sf_maps::draw::Flight) -> f32 {
        const BEFORE_IT_GROWS: f32 = 0.1;
        let Some(age) = self.age_before_this_frame.filter(|_| flight.full_damage_after != 0.0) else { return 1.0 };
        match flight.grows_at_once {
            false => (age / flight.full_damage_after).clamp(0.0, 1.0),
            true if age > flight.full_damage_after => 1.0,
            true => BEFORE_IT_GROWS,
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
            let meets = |flight: &Flight| spared.map_or(flight.settings.meets_layers, all_but);
            shot.flights.iter().map(|flight| Bullet::new(flight, &root, meets(flight), &mut random)).collect()
        });
        self.random = random;
        let charge = match source {
            Source::Shot(weapon) => self.anatomy.armory[weapon].settings.charge,
            _ => 1.0,
        };
        let Some(mut bullets) = bullets.filter(|bullets: &Vec<Bullet>| !bullets.is_empty()) else { return false };
        for bullet in &mut bullets {
            bullet.speed *= charge;
        }
        let shot = self.shot_of(source);
        let seconds_left = shot.map_or(0.0, |shot| shot.seconds);
        let shakes = shot.map(|shot| shot.shakes_at_start.clone()).unwrap_or_default();
        for (place, shake) in shakes {
            self.shake_at_start(scene, &shake, &Object::alone(&root.child(&place)));
        }
        self.volleys_fired += 1;
        self.volleys.push(Volley {
            id: self.volleys_fired,
            source,
            shooter,
            root,
            age: 0.0,
            age_before_this_frame: None,
            seconds_left,
            charge,
            bullets,
        });
        true
    }

    fn first_hit(
        &self,
        scene: &mut Scene,
        way: &Way,
        bullet: &Bullet,
        passes_players: bool,
    ) -> Option<(Option<ShapeId>, Hit)> {
        let Way { from, along, reach } = *way;
        let is_met = |layer: u8| bullet.meets_layers >> (layer % 32) & 1 == 1;
        let is_player = |scene: &Scene, shape: Option<ShapeId>| {
            let body = shape.and_then(|shape| scene.shapes[shape].body);
            passes_players && body.is_some_and(|body| self.owners.contains_key(&body))
        };
        let nearest =
            |one: &(Option<ShapeId>, Hit), other: &(Option<ShapeId>, Hit)| one.1.distance.total_cmp(&other.1.distance);
        let shapes = scene.nearest(&Cast { from, along, reach, radius: 0.0 }, |shape| is_met(shape.layer));
        let facets = self.facets.iter().filter(|facet| is_met(facet.layer));
        let facets = facets.filter_map(|facet| Some((None, facet.meets(from, along, reach)?)));
        let thin = facets.chain(shapes.map(|(shape, hit)| (Some(shape), hit))).min_by(nearest);
        if let Some(found) = thin.filter(|found| !is_player(scene, found.0)) {
            return Some(found);
        }
        let thick = scene.nearest(&Cast { from, along, reach, radius: THICKNESS }, |shape| is_met(shape.layer));
        thick.map(|(shape, hit)| (Some(shape), hit)).filter(|found| !is_player(scene, found.0))
    }

    pub(crate) fn fly(&mut self, stage: &mut Stage) {
        for mut volley in std::mem::take(&mut self.volleys) {
            let mut flights = self.shot_of(volley.source).map_or_else(Vec::new, |shot| shot.flights.clone());
            for flight in &mut flights {
                flight.settings.damage *= volley.charge;
                flight.settings.force *= volley.charge;
            }
            for (index, flight) in flights.iter().enumerate() {
                let mut bullet = volley.bullets[index];
                if bullet.state == BulletState::Flies {
                    self.fly_on(stage, &volley, index, &mut bullet, flight);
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
        whole @ Flight { settings: flight, on_hit, .. }: &Flight,
    ) {
        let holder = Holder::new(whole, &volley.root);
        let way = bullet.advance(flight, &holder);
        let Some((shape, hit)) = self.first_hit(&mut stage.scene, &way, bullet, flight.passes_players) else { return };
        let body = shape.and_then(|shape| stage.scene.shapes[shape].body);
        let struck = body.and_then(|body| self.owners.get(&body).copied());
        let (travels, strength) = (bullet.travels(flight), volley.damage_share(flight));
        let impact = Impact { flight, travels, toward: bullet.toward(), strength, hit };
        let mut impulse = travels * flight.force;
        if let Some((target, piece)) = struck {
            if self.turns_it_back(target, travels) {
                let blocker = &self.fighters[target];
                (bullet.turn, bullet.meets_layers, bullet.fall) =
                    (holder.turned(look_along(blocker.aim.forward)), all_but(blocker.layer), 0.0);
                let noted_by = volley.shooter.unwrap_or(target);
                self.fighters[noted_by].events.push(Event::Deflected { target });
                bullet.vanish_if_it_does(flight);
                return;
            }
            self.bullet_hits(stage, volley.shooter, (target, piece), &impact);
            bullet.end(flight, &hit, &holder);
        } else if let Some(body) = body.filter(|body| self.snake_with(*body).is_some()) {
            let damage = flight.damage * strength;
            if volley.shooter.is_none_or(|shooter| !self.fighters[shooter].is_moved_elsewhere()) {
                self.hurt_the_snake(body, |softness| damage.min(MOST_DAMAGE) * softness);
                let push_back = impulse * weight(&stage.scene, body) * strength;
                push(&mut stage.scene, body, push_back);
            }
            bullet.end(flight, &hit, &holder);
        } else {
            if let Some(body) =
                body.filter(|_| volley.shooter.is_some_and(|by| !self.fighters[by].is_moved_elsewhere()))
            {
                let weak_shots_count_twice = if flight.damage < WEAK { 2.0 } else { 1.0 };
                self.dent(stage, body, bullet.toward() * flight.damage * weak_shots_count_twice);
            }
            if let Some(body) = body.filter(|body| !stage.scene.bodies[*body].is_kinematic) {
                let heft = weight(&stage.scene, body);
                impulse *= heft;
                if bullet.bounces == 0 {
                    push(&mut stage.scene, body, impulse * heft * strength);
                }
            }
            if bullet.bounces > 0 { bullet.bounce(&hit, &holder) } else { bullet.end(flight, &hit, &holder) }
        }
        if bullet.state != BulletState::Flies {
            if let Some(shake) = on_hit.shakes.filter(|shake| volley.age >= shake.after_seconds) {
                self.shake_by(&shake, &Object::alone(&Transform { position: bullet.at, rotation: bullet.turn }));
            }
            if let Some(opening) = on_hit.opens {
                self.open(stage, &opening, bullet, volley.shooter);
            }
            self.come_down(stage, body, (volley.shooter, bullet), on_hit);
        }
        let (volley, source, after_seconds) = (volley.id, volley.source, volley.age);
        self.bursts.push(Burst { volley, source, bullet: index, after_seconds, struck: shape, impulse });
    }

    fn open(&mut self, stage: &mut Stage, opening: &Opening, bullet: &Bullet, shooter: Option<usize>) {
        let place = Transform { position: bullet.at, rotation: opening.rotation.unwrap_or(bullet.turn) };
        let source = Source::Effect(opening.makes);
        if !self.fire_bullets(&stage.scene, source, place, (None, shooter.filter(|_| opening.spares_its_maker))) {
            self.make(stage, source, place, None);
        }
    }

    fn come_down(
        &mut self,
        stage: &mut Stage,
        body: Option<BodyId>,
        (shooter, bullet): (Option<usize>, &Bullet),
        on_hit: &OnHit,
    ) {
        let normal = bullet.burst_toward.unwrap_or(FORWARD);
        let turn = if on_hit.faces == Faces::AwayFromTheWall { look_along(normal) } else { bullet.turn };
        let place = Transform { position: bullet.at, rotation: stored_rotation(turn) };
        if let Some(explosion) = on_hit.explodes {
            self.blast(stage, place.position, &explosion, None, None);
        }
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

    fn turns_it_back(&self, target: usize, travels: Vec3) -> bool {
        const FRESH: f32 = 0.3;
        let block = &self.fighters[target].block;
        block.is_up && block.since_start < FRESH && self.fighters[target].guards_against(travels)
    }

    fn bullet_hits(&mut self, stage: &mut Stage, by: Option<usize>, (target, piece): (usize, Piece), impact: &Impact) {
        let is_copy = |fighter: usize| self.fighters[fighter].is_moved_elsewhere();
        let acts = !is_copy(by.unwrap_or(target));
        let counts = if impact.flight.counts_for_its_victim { !is_copy(target) } else { acts };
        let is_disarmed_here = acts && !is_copy(target);
        let Impact { flight, travels, toward, strength, hit } = *impact;
        let damage = (flight.damage * strength).clamp(0.0, MOST_DAMAGE);
        let force = travels * flight.force;
        let body = match piece {
            Piece::Limb(limb) => {
                let softness = self.anatomy.softness[limb as usize];
                if counts {
                    self.shoot_a_limb(by, target, limb, damage * softness, flight, [hit.point, toward]);
                }
                Some(self.fighters[target].bodies[limb as usize])
            }
            Piece::Weapon => {
                let body = self.fighters[target].held.as_ref().map(crate::Held::body);
                if is_disarmed_here {
                    self.hurt_the_weapon_of(stage, target, damage);
                }
                body
            }
        };
        if !acts {
            return;
        }
        if let Some(body) = body {
            let heft = weight(&stage.scene, body);
            push(&mut stage.scene, body, force * heft * strength);
        }
        let torso = self.fighters[target].bodies[Limb::Torso as usize];
        push(&mut stage.scene, torso, toward * flight.torso_force * strength);
        let told = match piece {
            Piece::Limb(limb) => Some(limb),
            Piece::Weapon => None,
        };
        let kind = PushKind::Impulse;
        for limb in told.into_iter().chain((flight.torso_force != 0.0).then_some(Limb::Torso)) {
            if let Some(by) = by {
                self.fighters[by].events.push(Event::Pushed { fighter: target, limb, force, kind });
            }
        }
    }

    fn shoot_a_limb(
        &mut self,
        by: Option<usize>,
        target: usize,
        limb: Limb,
        damage: f32,
        flight: &sf_maps::draw::Flight,
        [at, toward]: [Vec3; 2],
    ) {
        if flight.freezes {
            self.fighters[target].freeze(limb);
        }
        match by {
            Some(by) if !flight.counts_for_its_victim => {
                self.wound(by, target, damage, Means::Shot, Some((at, toward)));
            }
            _ => self.hurt_by_nobody(target, damage),
        }
    }

    pub(crate) fn pass_the_shots(&mut self, stage: &mut Stage, seconds: f32) {
        const LONGEST: f32 = 0.02;
        const SHORTEST_WAIT: f32 = 0.001;
        let mut opened = Vec::new();
        for mut volley in std::mem::take(&mut self.volleys) {
            volley.age_before_this_frame = Some(volley.age);
            volley.age += seconds;
            let shot = self.shot_of(volley.source);
            let flights = shot.iter().flat_map(|shot| &shot.flights);
            for (bullet, flight) in volley.bullets.iter_mut().zip(flights) {
                if bullet.state == BulletState::Flies && falls(&flight.settings) {
                    bullet.fall(&flight.settings, &Holder::new(flight, &volley.root), seconds);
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

fn all_but(layer: u8) -> u32 {
    !(1 << (layer % 32))
}

fn weight(scene: &Scene, body: BodyId) -> f32 {
    (scene.bodies[body].mass / 100.0).clamp(0.01, 1.0)
}

fn push(scene: &mut Scene, body: BodyId, impulse: Vec3) {
    scene.bodies[body].shove(impulse, Push::Impulse);
}

#[cfg(test)]
mod tests {
    use sf_physics::math::{Quat, Transform, Vec3, vec3};
    use sf_physics::unity::Local;

    use super::{Bullet, Flight, Holder};
    use crate::puppet::{GUN, puppet};

    const RECORDED_PLACES_AND_DIRECTIONS: [[u32; 4]; 6] = [
        [0x3fc5_4f95, 0x407d_681c, 0x3da7_6dc7, 0xbf7f_24a0],
        [0x3fcf_bbba, 0x403d_e046, 0x3da7_6dc8, 0xbf7f_24a0],
        [0x3fda_27df, 0x3ffc_b0e2, 0x3da7_6dc9, 0xbf7f_24a0],
        [0x3fe4_9404, 0x3f7b_4270, 0x3da7_6dca, 0xbf7f_24a0],
        [0x3fef_002a, 0xbc37_3600, 0x3da7_6dcb, 0xbf7f_24a0],
        [0x3ff9_6c50, 0xbf80_7e14, 0x3da7_6dcc, 0xbf7f_24a0],
    ];

    #[test]
    fn a_pellet_that_a_shot_holds_flies_as_in_the_game() {
        let still = Local { position: Vec3::ZERO, rotation: Quat::IDENTITY, scale: vec3(1.0, 1.0, 1.0) };
        let shot = puppet().armory[GUN].shot.clone().expect("the gun shoots");
        let mut flight = Flight { own_and_parents: vec![still; 2], ..shot.flights[0].clone() };
        flight.settings.speed = 60.0;
        let [y, z, turn_y, turn_z] = [0x3fba_e370, 0x409e_77f9, 0x3f7f_c922, 0x3d27_91d9].map(f32::from_bits);
        let root = Transform { position: vec3(0.0, y, z), rotation: Quat { x: 0.0, y: turn_y, z: turn_z, w: 0.0 } };
        let mut bullet = Bullet::new(&flight, &root, 0, &mut fastrand::Rng::with_seed(0));
        for wanted in RECORDED_PLACES_AND_DIRECTIONS {
            bullet.advance(&flight.settings, &Holder::new(&flight, &root));
            let toward = bullet.toward();
            assert_eq!([bullet.at.y, bullet.at.z, toward.y, toward.z].map(f32::to_bits), wanted);
        }
    }
}

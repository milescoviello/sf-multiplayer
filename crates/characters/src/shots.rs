use serde::{Deserialize, Serialize};
use sf_maps::{Call, CallAction, DelayedSpawn, Explosion, Faces, Node, Part, Shake, Tree};
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::script::turn_vector;
use sf_physics::unity::{Local, Object, euler_degrees, from_euler_degrees, look_along, stored_rotation};
use sf_physics::{BodyId, ShapeId};
use sf_stage::Stage;

use crate::devices::{Source, Stuck, shakes, shakes_called};
use crate::fighter::{Brawl, Event, Fighter};
use crate::gravity::Gravity;
use crate::projectile_bounce::ProjectileBounce;
use crate::projectile_collision::ProjectileCollision;
use crate::ray_cast_forward::RayCastForward;
use crate::solid_shot::{SolidShot, solid_parts};

const FORWARD: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Flight {
    pub own_and_parents: Vec<Local>,
    pub settings: sf_maps::draw::Flight,
    pub node: usize,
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
    pub hides: Option<usize>,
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
                    let hidden = impact.calls.iter().find(|call| call.action == CallAction::SetActive { on: false });
                    found.hides = hidden.map(|call| call.node as usize);
                    let explodes = impact.calls.iter().find(|call| call.action == CallAction::Explode);
                    found.shakes = impact.calls.iter().find_map(|call| match call.action {
                        CallAction::Shake { which } => shakes_called(tree, call.node as usize, which).next().copied(),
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
    pub(crate) shells_fly_for: f32,
    pub(crate) solid: Option<Tree>,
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
    pub(crate) own: Local,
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
    pub only_bosses: bool,
    pub solid: Option<SolidShot>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BurstKind {
    Hit,
    Bounce,
    Neither,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Burst {
    pub volley: u64,
    pub source: Source,
    pub bullet: usize,
    pub after_seconds: f32,
    pub struck: Option<ShapeId>,
    pub force_added: Option<Vec3>,
    pub kind: BurstKind,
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
            node: flight.node,
            on_hit: OnHit::default(),
            lasts_seconds: f32::MAX,
            opens_after: None,
        });
        let shells = shot.scene.particles.iter().map(|particles| &particles.system);
        let shells = shells.filter(|shells| shells.collides && shells.plays_on_awake);
        let shells_fly_for = shells.map(|shells| shells.start_lifetime.least()).fold(0.0, f32::max);
        let (flights, seconds) = (flights.collect(), shot.seconds);
        Self { flights, seconds, shakes_at_start: vec![], shells_fly_for, solid: None }
    }

    pub(crate) fn act_as(&mut self, tree: &Tree) {
        let is_bullet = |node: &usize| tree.nodes[*node].parts.iter().any(|part| matches!(part, Part::Impact(_)));
        for (flight, node) in self.flights.iter_mut().zip((0..tree.nodes.len()).filter(is_bullet)) {
            (flight.node, flight.on_hit) = (node, OnHit::of(node, tree));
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
        self.solid = solid_parts(tree).filter(|_| !self.flights.is_empty());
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
}

impl Bullet {
    pub(crate) fn new(index: usize, flight: &Flight, root: &Transform, mask: u32, random: &mut fastrand::Rng) -> Self {
        let holder = Holder::new(flight, root);
        let is_held = flight.own_and_parents.len() > 1;
        let own = flight.own_and_parents[0];
        let own = if is_held { own } else { Local { position: root.position, rotation: root.rotation, ..own } };
        let place = if is_held { holder.0.holding(own).place() } else { *root };
        let settings = &flight.settings;
        let ray = sf_maps::draw::RayCastForward { mask, ..settings.forward };
        let mut bullet = Self {
            at: place.position,
            turn: place.rotation,
            state: BulletState::Flies,
            burst_toward: None,
            index,
            own,
            forward: RayCastForward::new(ray),
            collision: ProjectileCollision::new(settings.collision),
            bounce: settings.bounce.map(ProjectileBounce::new),
            gravity: settings.gravity.map(Gravity::new),
            seconds_left: flight.lasts_seconds,
            timed: 0.0,
        };
        if let Some(distance) = settings.starts_ahead {
            bullet.stand_at(bullet.at + bullet.toward() * distance, &holder);
        }
        RayCastForward::start(ray, &mut bullet, &holder, random);
        bullet
    }

    pub(crate) fn stand_at(&mut self, position: Vec3, Holder(holder): &Holder) {
        self.own.position = holder.inverse_point(position);
        self.at = holder.point(self.own.position);
    }

    pub(crate) fn turn_to(&mut self, rotation: Quat, Holder(holder): &Holder) {
        let place = Transform { position: Vec3::ZERO, rotation };
        self.own.rotation = holder.local(&place, self.own.scale).rotation;
        self.turn = holder.kept(&place).rotation;
    }

    pub(crate) fn level(&mut self, holder: &Holder) {
        let Vec3 { y, z, .. } = self.toward();
        self.turn_to(look_along(vec3(0.0, y, z)), holder);
    }

    pub fn toward(&self) -> Vec3 {
        turn_vector(self.turn, FORWARD)
    }

    pub fn velocity(&self) -> Vec3 {
        self.toward() * self.forward.speed
    }
}

impl Brawl {
    pub fn fire(&mut self, stage: &mut Stage, shooter: usize, weapon: usize, from: Vec3, toward: Vec3) -> Option<u64> {
        let root = Transform { position: vec3(0.0, from.y, from.z), rotation: stored_rotation(look_along(toward)) };
        self.throw_out_shells(Source::Shot(weapon));
        if self.anatomy.armory.get(weapon)?.shot.as_ref().is_some_and(|shot| !shot.flights.is_empty()) {
            self.fire_bullets(stage, Source::Shot(weapon), root, (Some(shooter), Some(shooter)));
            return None;
        }
        self.make_from(stage, Source::Shot(weapon), (from, root), Some(shooter), None)
    }

    pub(crate) fn throw_out_shells(&mut self, source: Source) {
        let fly_for = self.shot_of(source).map_or(0.0, |shot| shot.shells_fly_for);
        self.new_shells_fly_for = self.new_shells_fly_for.max(fly_for);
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
        stage: &mut Stage,
        source: Source,
        root: Transform,
        (shooter, spared): (Option<usize>, Option<usize>),
    ) -> bool {
        let spared = spared.map(|spared| self.fighters[spared].layer);
        let mut random = self.random.clone();
        let bullets = self.shot_of(source).map(|shot| {
            let mask = |flight: &Flight| {
                let own = flight.settings.forward;
                spared.filter(|_| !own.dont_change_mask).map_or(own.mask, |layer| !(1 << (layer % 32)))
            };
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
            self.shake_at_start(&stage.scene, &shake, &Object::alone(&root.child(&place)));
        }
        let is_boss = |fighter: &Fighter| fighter.controller.can_fly && !fighter.info.is_dead;
        let only_bosses = matches!(source, Source::Shot(weapon) if self.anatomy.armory[weapon].settings.is_boss_only)
            && self.fighters.iter().filter(|fighter| !fighter.bodies.is_empty()).any(is_boss);
        let layer = shooter.map(|shooter| self.fighters[shooter].layer);
        let solid = self.shot_of(source).and_then(|shot| shot.solid.clone());
        let solid = solid.map(|solid| SolidShot::load(solid, stage, root, layer));
        self.volleys_fired += 1;
        let (id, age) = (self.volleys_fired, 0.0);
        self.volleys.push(Volley { id, source, shooter, root, age, seconds_left, bullets, only_bosses, solid });
        true
    }

    /// Unity starts what a script makes in its `Update` in the same frame, and what a coroutine makes in the next one.
    /// The guns that lie around cast their rays in between.
    pub(crate) fn start_the_newest_shot(&mut self, stage: &mut Stage) {
        let casts_rays = !self.loose.is_empty();
        if let Some(solid) = self.volleys.last_mut().and_then(|volley| volley.solid.as_mut()) {
            if casts_rays {
                stage.scene.update_who_was_placed();
            }
            solid.start(stage);
        }
    }

    pub(crate) fn fly(&mut self, stage: &mut Stage) {
        for mut volley in std::mem::take(&mut self.volleys) {
            let flights = self.shot_of(volley.source).map_or_else(Vec::new, |shot| shot.flights.clone());
            let mut solid = volley.solid.take();
            if let Some(solid) = &mut solid {
                solid.start(stage);
            }
            for (index, flight) in flights.iter().enumerate() {
                let mut bullet = volley.bullets[index];
                if bullet.state != BulletState::Flies {
                    continue;
                }
                RayCastForward::fixed_update(self, stage, (&volley, solid.as_mut()), &mut bullet, flight);
                volley.bullets[index] = bullet;
                if let Some(solid) = solid.as_mut().filter(|_| bullet.state != BulletState::Flies) {
                    solid.follow(stage, &bullet, flight);
                    if let Some(hidden) = flight.on_hit.hides {
                        solid.remove(stage, hidden);
                    }
                }
            }
            volley.solid = solid;
            self.volleys.push(volley);
        }
        self.take_away_the_shots_that_were_hit();
    }

    /// The game takes a shot away at the end of the frame in which another one hits its block, so several can still hit it.
    fn take_away_the_shots_that_were_hit(&mut self) {
        for shape in std::mem::take(&mut self.shots_hit) {
            for index in 0..self.volleys.len() {
                let Some(solid) = &self.volleys[index].solid else { continue };
                let Some(shot) = self.shot_of(self.volleys[index].source) else { continue };
                let hit = shot.flights.iter().position(|flight| solid.has_shape_below(flight.node, shape));
                if let Some(hit) = hit {
                    self.volleys[index].bullets[hit].state = BulletState::Gone;
                }
            }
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
        if !self.fire_bullets(stage, source, place, (None, shooter.filter(|_| opening.spares_its_maker))) {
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
                Gravity::update(bullet, &Holder::new(flight, &volley.root), seconds);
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
            let flights = shot.iter().flat_map(|shot| &shot.flights);
            for (bullet, flight) in volley.bullets.iter().zip(flights) {
                if let Some(solid) = volley.solid.as_mut().filter(|_| bullet.state == BulletState::Gone) {
                    solid.remove(stage, flight.node);
                }
            }
            if volley.seconds_left >= 0.0 && volley.bullets.iter().any(|bullet| bullet.state != BulletState::Gone) {
                self.volleys.push(volley);
            } else if let Some(solid) = &mut volley.solid {
                solid.remove(stage, 0);
            }
        }
        for (opening, bullet, shooter) in opened {
            self.open(stage, &opening, &bullet, shooter);
        }
    }
}

use serde::{Deserialize, Serialize};
use sf_maps::{CallAction, Explosion, Faces, Node, Part, Shake, Tree, UnityRandom};
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::script::turn_vector;
use sf_physics::unity::{Local, Object, euler_degrees, look_along};
use sf_physics::{BodyId, ShapeId};
use sf_stage::{PlayRandomClip, ShrinkOverTime, Stage, draws_of_a_copy};

use crate::add_shake::AddShake;
use crate::anatomy::Anatomy;
use crate::devices::{Birth, Source, explosions, instantiated_at, shakes, shakes_called};
use crate::fighter::{Brawl, Event, Fighter};
use crate::gravity::Gravity;
use crate::levels::{News, Thing};
use crate::projectile_bounce::ProjectileBounce;
use crate::projectile_collision::ProjectileCollision;
use crate::ray_cast_forward::RayCastForward;
use crate::solid_shot::{SolidShot, solid_parts};
use crate::spawn_object::SpawnObject;
use crate::sticky_object::SpawnStickyObject;
use crate::weapon::Fired;

const FULL_SIZE: Vec3 = Vec3 { x: 1.0, y: 1.0, z: 1.0 };
const FORWARD: Vec3 = Vec3 { x: 0.0, y: 0.0, z: 1.0 };

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Flight {
    pub own_and_parents: Vec<Local>,
    pub settings: sf_maps::draw::Flight,
    pub node: usize,
    pub on_hit: OnHit,
    pub lasts_seconds: f32,
    pub is_a_snipers: bool,
    pub(crate) spawns_after: Option<(f32, SpawnObject)>,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct OnHit {
    pub makes: Option<usize>,
    pub faces: Faces,
    pub(crate) spawn_sticky_object: Option<SpawnStickyObject>,
    pub explodes: Option<Explosion>,
    pub shakes: Option<Shake>,
    pub(crate) spawn_object: Option<SpawnObject>,
    pub hides: Option<usize>,
    clips: i32,
}

impl OnHit {
    fn of(node: usize, tree: &Tree) -> Self {
        let mut found = Self::default();
        for part in &tree.nodes[node].parts {
            match part {
                Part::Impact(impact) => {
                    found.makes = impact.makes.map(usize::from);
                    found.faces = impact.faces;
                    found.spawn_object = SpawnObject::called_by(&impact.calls, tree);
                    let hidden = impact.calls.iter().find(|call| call.action == CallAction::SetActive { on: false });
                    found.hides = hidden.map(|call| call.node as usize);
                    found.shakes = impact.calls.iter().find_map(|call| match call.action {
                        CallAction::Shake { which } => shakes_called(tree, call.node as usize, which).next().copied(),
                        _ => None,
                    });
                    let heard = impact.calls.iter().find(|call| call.action == CallAction::EnableRandomClip);
                    let parts = heard.map_or(&[][..], |call| &tree.nodes[call.node as usize].parts);
                    let clips = parts.iter().find_map(|part| match part {
                        Part::PlayRandomClip { clips, .. } => Some(*clips),
                        _ => None,
                    });
                    found.clips = clips.unwrap_or_default();
                    found.explodes = impact.calls.iter().find_map(|call| match call.action {
                        CallAction::Explode { which } => {
                            explosions(tree, call.node as usize).nth(which.unwrap_or_default()).copied()
                        }
                        _ => None,
                    });
                }
                Part::SpawnStickyObject { sticky_object } => {
                    found.spawn_sticky_object = Some(SpawnStickyObject { sticky_object: usize::from(*sticky_object) });
                }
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
    pub(crate) draws_when_awake: Vec<[f32; 2]>,
    pub(crate) clips_at_the_start: i32,
    pub(crate) shells_fly_for: f32,
    pub(crate) solid: Option<Tree>,
    pub(crate) goes_with_the_level: bool,
    pub(crate) flight_with_the_speaker: Option<usize>,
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
    pub(crate) has_spawned_its_object: bool,
    add_shake: Option<AddShake>,
    clips_to_start: i32,
    seconds_left: f32,
    timed: f32,
}

#[derive(Clone, Debug)]
pub struct Volley {
    pub id: u64,
    pub source: Source,
    pub shooter: Option<usize>,
    pub root: Transform,
    pub made_at: Vec3,
    pub age: f32,
    seconds_left: f32,
    pub bullets: Vec<Bullet>,
    pub only_bosses: bool,
    pub solid: Option<SolidShot>,
    pub size: Vec3,
    pub(crate) goes_with_the_level: bool,
    shrinks: Option<ShrinkOverTime>,
    pub clip_at_the_start: Option<usize>,
    flight_with_the_speaker: Option<usize>,
    turn: u64,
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
    pub at: Vec3,
    pub after_seconds: f32,
    pub heard: [Option<usize>; 2],
    pub struck: Option<ShapeId>,
    pub force_added: Option<Vec3>,
    pub kind: BurstKind,
}

impl Volley {
    pub(crate) fn holder(&self, flight: &Flight) -> Holder {
        Holder::new(flight, &self.root, self.size)
    }

    /// All bullets of a shot play their hits through one of them, and that one can be gone before the others.
    pub(crate) fn has_a_speaker(&self) -> bool {
        self.flight_with_the_speaker.is_none_or(|flight| self.bullets[flight].state != BulletState::Gone)
    }

    pub(crate) fn start_to_shrink(&mut self) {
        self.shrinks = Some(ShrinkOverTime::default());
    }

    fn shrink(&mut self, stage: &mut Stage, flights: &[Flight], seconds: f32) {
        let Some(shrinks) = &mut self.shrinks else { return };
        self.size = shrinks.shrink(FULL_SIZE, seconds);
        let is_gone = shrinks.is_gone();
        if let Some(solid) = &mut self.solid {
            solid.shrink_to(stage, self.size);
        }
        for (bullet, flight) in self.bullets.iter_mut().zip(flights) {
            bullet.hang_from(&Holder::new(flight, &self.root, self.size));
            if is_gone {
                bullet.state = BulletState::Gone;
            }
        }
    }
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
            is_a_snipers: nodes[flight.node].name.contains("Sniper"),
            spawns_after: None,
        });
        let shells = shot.scene.particles.iter().map(|particles| &particles.system);
        let shells = shells.filter(|shells| shells.collision.is_some() && shells.plays_on_awake);
        let shells_fly_for = shells.map(|shells| shells.start_lifetime.least()).fold(0.0, f32::max);
        let (flights, seconds) = (flights.collect(), shot.seconds);
        Self {
            flights,
            seconds,
            shakes_at_start: vec![],
            draws_when_awake: vec![],
            clips_at_the_start: 0,
            shells_fly_for,
            solid: None,
            goes_with_the_level: false,
            flight_with_the_speaker: shot.flight_with_the_speaker,
        }
    }

    pub(crate) fn act_as(&mut self, tree: &Tree) {
        let is_bullet = |node: &usize| tree.nodes[*node].parts.iter().any(|part| matches!(part, Part::Impact(_)));
        for (flight, node) in self.flights.iter_mut().zip((0..tree.nodes.len()).filter(is_bullet)) {
            (flight.node, flight.on_hit) = (node, OnHit::of(node, tree));
            for part in &tree.nodes[node].parts {
                match part {
                    Part::RemoveAfter { seconds } => flight.lasts_seconds = *seconds,
                    Part::TimeEvent { seconds, calls, .. } => {
                        flight.spawns_after = SpawnObject::called_by(calls, tree).map(|own| (*seconds, own));
                    }
                    _ => {}
                }
            }
        }
        let at_start = |node: usize| {
            shakes(tree, node).filter(|shake| shake.at_start).map(move |shake| (place_in(tree, node), *shake))
        };
        self.shakes_at_start = (0..tree.nodes.len()).flat_map(at_start).collect();
        self.draws_when_awake = draws_of_a_copy(tree);
        let clips = tree.nodes.iter().flat_map(|node| &node.parts).find_map(|part| match part {
            Part::PlayRandomClip { clips, enabled: true } => Some(*clips),
            _ => None,
        });
        self.clips_at_the_start = clips.unwrap_or_default();
        self.goes_with_the_level = tree.nodes[0].parts.iter().any(|part| matches!(part, Part::RemovedOnLevelChange));
        self.solid = solid_parts(tree).filter(|_| !self.flights.is_empty());
    }
}

fn draw_a_clip(clips: i32, random: &mut UnityRandom) -> usize {
    PlayRandomClip::clip(clips, |[low, high]| random.range(low, high) as f32)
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
    pub(crate) fn new(flight: &Flight, root: &Transform, size: Vec3) -> Self {
        let mut above = flight.own_and_parents.iter().skip(1).copied().collect::<Vec<_>>();
        if let Some(shot) = above.last_mut() {
            let Vec3 { x, y, z } = shot.scale;
            let scale = vec3(x * size.x, y * size.y, z * size.z);
            *shot = Local { position: root.position, rotation: root.rotation, scale };
        }
        let mut above = above.into_iter();
        Self(above.next().map_or_else(Object::world, |nearest| Object::new(nearest, above)))
    }
}

impl Bullet {
    pub(crate) fn new(index: usize, flight: &Flight, root: &Transform, mask: u32) -> Self {
        let holder = Holder::new(flight, root, FULL_SIZE);
        let is_held = flight.own_and_parents.len() > 1;
        let own = flight.own_and_parents[0];
        let own = if is_held { own } else { Local { position: root.position, rotation: root.rotation, ..own } };
        let place = if is_held { holder.0.place_of_a_child(own) } else { *root };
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
            has_spawned_its_object: false,
            add_shake: flight.on_hit.shakes.map(AddShake),
            clips_to_start: 0,
            seconds_left: flight.lasts_seconds,
            timed: 0.0,
        };
        if let Some(distance) = settings.starts_ahead {
            bullet.stand_at(bullet.at + bullet.toward() * distance, &holder);
        }
        bullet
    }

    fn hang_from(&mut self, Holder(holder): &Holder) {
        self.at = holder.point(self.own.position);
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

/// What a weapon makes draws when it awakes, before the weapon plays its sound, and everything else about it follows at the
/// end of the frame.
pub(crate) fn awake<T>(stage: &mut Stage, awakes: Option<UnityRandom>, born: impl FnOnce(&mut Stage) -> T) -> T {
    let Some(awakes) = awakes else { return born(stage) };
    let now = std::mem::replace(&mut stage.random, awakes);
    let made = born(stage);
    stage.random = now;
    made
}

fn shot_of(anatomy: &Anatomy, source: Source) -> Option<&Shot> {
    match source {
        Source::Shot(weapon) => anatomy.armory.get(weapon)?.shot.as_ref(),
        Source::Effect(effect) => anatomy.bursts.get(effect),
        Source::Spawned(_) => None,
    }
}

impl Brawl {
    pub fn fire(&mut self, stage: &mut Stage, shooter: usize, weapon: usize, from: Vec3, toward: Vec3) -> Option<u64> {
        self.fire_from(stage, shooter, Fired { weapon, from, toward, sync_index: None, awakes: None })
    }

    pub(crate) fn fire_from(&mut self, stage: &mut Stage, shooter: usize, fired: Fired) -> Option<u64> {
        let Fired { weapon, from, toward, awakes, .. } = fired;
        let root = Transform { position: vec3(0.0, from.y, from.z), rotation: look_along(toward) };
        self.throw_out_shells(Source::Shot(weapon));
        if self.anatomy.armory.get(weapon)?.shot.as_ref().is_some_and(|shot| !shot.flights.is_empty()) {
            self.fire_bullets(stage, Source::Shot(weapon), root, (Some(shooter), Some(shooter)), awakes);
            self.volleys.last_mut()?.made_at = from;
            return None;
        }
        self.make_from(stage, Source::Shot(weapon), (from, root), Some(shooter), Birth { awakes, sticky: None })
    }

    pub(crate) fn throw_out_shells(&mut self, source: Source) {
        let fly_for = self.shot_of(source).map_or(0.0, |shot| shot.shells_fly_for);
        self.new_shells_fly_for = self.new_shells_fly_for.max(fly_for);
    }

    pub(crate) fn shot_of(&self, source: Source) -> Option<&Shot> {
        shot_of(&self.anatomy, source)
    }

    pub(crate) fn fire_bullets(
        &mut self,
        stage: &mut Stage,
        source: Source,
        root: Transform,
        (shooter, spared): (Option<usize>, Option<usize>),
        awakes: Option<UnityRandom>,
    ) -> bool {
        let root = instantiated_at(root);
        let spared = spared.map(|spared| self.fighters[spared].own_layer);
        let bullets = self.shot_of(source).filter(|shot| !shot.flights.is_empty()).map(|shot| {
            let mask = |flight: &Flight| {
                let own = flight.settings.forward;
                spared.filter(|_| !own.dont_change_mask).map_or(own.mask, |layer| !(1 << (layer % 32)))
            };
            awake(stage, awakes, |stage| {
                for [low, high] in &shot.draws_when_awake {
                    stage.random.between(*low, *high);
                }
            });
            let flights = shot.flights.iter().enumerate();
            flights.map(|(index, flight)| Bullet::new(index, flight, &root, mask(flight))).collect::<Vec<_>>()
        });
        let charge = match source {
            Source::Shot(weapon) => self.anatomy.armory[weapon].settings.charge,
            _ => 1.0,
        };
        let Some(mut bullets) = bullets else { return false };
        for bullet in &mut bullets {
            let own = &mut bullet.collision.own;
            for charged in [&mut bullet.forward.speed, &mut own.damage, &mut own.force] {
                *charged = (f64::from(*charged) * charge) as f32;
            }
        }
        let shot = self.shot_of(source);
        let seconds_left = shot.map_or(0.0, |shot| shot.seconds);
        let goes_with_the_level = shot.is_some_and(|shot| shot.goes_with_the_level);
        let flight_with_the_speaker = shot.and_then(|shot| shot.flight_with_the_speaker);
        let is_boss = |fighter: &Fighter| fighter.controller.can_fly && !fighter.info.is_dead;
        let only_bosses = matches!(source, Source::Shot(weapon) if self.anatomy.armory[weapon].settings.is_boss_only)
            && self.fighters.iter().filter(|fighter| fighter.is_here()).any(is_boss);
        let layer = shooter.map(|shooter| self.fighters[shooter].layer);
        let solid = self.shot_of(source).and_then(|shot| shot.solid.clone());
        let solid = solid.map(|solid| SolidShot::load(solid, stage, root, layer));
        self.volleys_fired += 1;
        let (id, age) = (self.volleys_fired, 0.0);
        self.volleys.push(Volley {
            id,
            source,
            shooter,
            root,
            made_at: root.position,
            age,
            seconds_left,
            bullets,
            only_bosses,
            solid,
            size: FULL_SIZE,
            goes_with_the_level,
            shrinks: None,
            clip_at_the_start: None,
            flight_with_the_speaker,
            turn: stage.next_in_the_order_of_updates(),
        });
        if !self.is_updating {
            self.start_the_bullets(stage, self.volleys.len() - 1);
        }
        true
    }

    fn start_the_bullets(&mut self, stage: &mut Stage, place: usize) {
        let volley = &mut self.volleys[place];
        let (root, size) = (volley.root, volley.size);
        let Some(shot) = shot_of(&self.anatomy, volley.source) else { return };
        let clips = shot.clips_at_the_start;
        volley.clip_at_the_start = (clips > 0).then(|| draw_a_clip(clips, &mut stage.random));
        for bullet in &mut volley.bullets {
            let holder = Holder::new(&shot.flights[bullet.index], &root, size);
            RayCastForward::start(bullet, &holder, &mut stage.random);
        }
        for (place, shake) in shot.shakes_at_start.clone() {
            self.shake_at_start(&stage.scene, &shake, &Object::alone(&root.child(&place)));
        }
    }

    /// Unity starts what a script makes in its `Update` in the same frame, and what a coroutine makes in the next one.
    /// The guns that lie around cast their rays in between.
    pub(crate) fn start_the_shots(&mut self, stage: &mut Stage, volleys_before: u64) {
        let casts_rays = !self.loose.is_empty();
        let new = self.volleys.partition_point(|volley| volley.id <= volleys_before);
        for place in new..self.volleys.len() {
            self.start_the_bullets(stage, place);
            let Some(solid) = &mut self.volleys[place].solid else { continue };
            if casts_rays {
                stage.scene.update_who_was_placed();
            }
            solid.start(stage);
        }
    }

    /// Unity calls every `FixedUpdate` in the order in which the scripts were switched on.
    pub(crate) fn update_maps_shots_and_devices(&mut self, stage: &mut Stage) {
        enum Made {
            Level(u64),
            Device(u64),
            Shot(u64),
        }
        let levels = self.levels.iter().map(|(id, level)| (level.turn, Made::Level(*id)));
        let devices = self.devices.iter().filter(|(id, _)| !self.yet_to_begin.contains(&Thing::Device(**id)));
        let devices = devices.map(|(id, device)| (device.level.turn, Made::Device(*id)));
        let shots = self.volleys.iter().map(|volley| (volley.turn, Made::Shot(volley.id)));
        let mut turns: Vec<(u64, Made)> = levels.chain(devices).chain(shots).collect();
        turns.sort_by_key(|(turn, _)| *turn);
        for (_, made) in turns {
            match made {
                Made::Level(id) => self.levels.get_mut(&id).into_iter().for_each(|level| level.before_the_step(stage)),
                Made::Device(id) => self.update_the_device(stage, id),
                Made::Shot(id) => self.fly(stage, id),
            }
        }
        self.take_away_the_shots_that_were_hit();
    }

    fn fly(&mut self, stage: &mut Stage, id: u64) {
        let Some(index) = self.volleys.iter().position(|volley| volley.id == id) else { return };
        let mut volley = self.volleys.remove(index);
        let flights = self.shot_of(volley.source).map(|shot| shot.flights.clone()).unwrap_or_default();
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
        self.volleys.insert(index, volley);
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

    pub(crate) fn invoke_the_hit_event(
        &mut self,
        stage: &mut Stage,
        volley: &Volley,
        bullet: &mut Bullet,
        on_hit: &OnHit,
    ) {
        if let Some(AddShake(shake)) = bullet.add_shake {
            self.shake_by(&shake, &Object::alone(&Transform { position: bullet.at, rotation: bullet.turn }));
        }
        if let Some(spawn_object) = on_hit.spawn_object {
            spawn_object.go(self, stage, bullet, volley.shooter);
        }
        bullet.clips_to_start = on_hit.clips;
        if let Some(explosion) = on_hit.explodes {
            crate::Explosion::new(&explosion, None).explode(self, stage, bullet.at);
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
        let place = Transform { position: bullet.at, rotation: turn };
        if let Some(effect) = on_hit.makes {
            let turn = if on_hit.faces == Faces::Nowhere { Quat::IDENTITY } else { place.rotation };
            let place = Transform { rotation: turn, ..place };
            match self.shared_twin(effect).filter(|_| !stage.side.makes_shared_things()) {
                Some(spawnable) => self.ask_for(spawnable, &place, shooter),
                None => {
                    self.make(stage, Source::Effect(effect), place, None);
                }
            }
        }
        if let Some(spawn_sticky_object) = on_hit.spawn_sticky_object {
            spawn_sticky_object.hit(self, stage, &place, (body, shooter));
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

    pub(crate) fn pass_the_shots(&mut self, stage: &mut Stage, seconds: f32, volleys_before: u64) {
        const LONGEST: f32 = 0.02;
        const SHORTEST_WAIT: f32 = 0.001;
        let (mut called, mut heard) = (Vec::new(), Vec::new());
        for mut volley in std::mem::take(&mut self.volleys) {
            if volley.id > volleys_before {
                self.volleys.push(volley);
                continue;
            }
            volley.age += seconds;
            let shot = self.shot_of(volley.source);
            let flights = shot.iter().flat_map(|shot| &shot.flights);
            for (bullet, flight) in volley.bullets.iter_mut().zip(flights) {
                bullet.collision.update(seconds);
                bullet.add_shake.iter_mut().for_each(|own| own.update(seconds));
                Gravity::update(bullet, &Holder::new(flight, &volley.root, volley.size), seconds);
            }
            let flights = shot.iter().flat_map(|shot| &shot.flights);
            for (bullet, flight) in volley.bullets.iter_mut().zip(flights) {
                if bullet.state == BulletState::Gone {
                    continue;
                }
                if bullet.clips_to_start > 0 {
                    let clips = std::mem::take(&mut bullet.clips_to_start);
                    let clip = draw_a_clip(clips, &mut stage.random);
                    heard.push(News::OfAShot { volley: volley.id, clip });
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
                if let Some((_, own)) = flight.spawns_after.filter(|(after, _)| bullet.timed > *after) {
                    called.push((own, *bullet, volley.shooter));
                    bullet.state = BulletState::Gone;
                }
                if bullet.seconds_left < 0.0 {
                    bullet.state = BulletState::Gone;
                }
            }
            volley.shrink(stage, shot.map_or(&[], |shot| &shot.flights), seconds);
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
        self.news.extend(heard);
        for (spawn_object, mut bullet, shooter) in called {
            spawn_object.go(self, stage, &mut bullet, shooter);
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use sf_maps::PhysicsSettings;
    use sf_physics::math::{Vec3, vec3};
    use sf_physics::unity::{look_along, stored_rotation};
    use sf_stage::Stage;

    use super::BulletState;
    use crate::levels::MAP;
    use crate::puppet::{GUN, ground, puppet};
    use crate::{Anatomy, Brawl};

    const ALONG: Vec3 = vec3(0.0, 0.0, 1.0);

    fn someone_with(anatomy: Anatomy) -> (Stage, Brawl) {
        let (mut stage, mut brawl) = (Stage::new(&PhysicsSettings::default()), Brawl::new(anatomy));
        brawl.join(&mut stage, vec3(0.0, 40.0, -20.0));
        (stage, brawl)
    }

    #[test]
    fn a_shot_falls_silent_with_the_bullet_that_holds_its_speaker() {
        let heard = |is_speaker_gone: bool| {
            let mut anatomy = puppet();
            let shot = Arc::make_mut(&mut anatomy.armory)[GUN].shot.as_mut().expect("a shot");
            shot.flights = vec![shot.flights[0].clone(); 2];
            shot.flight_with_the_speaker = Some(0);
            let (mut stage, mut brawl) = someone_with(anatomy);
            stage.add(&ground([0.0, 0.0, 2.5], [1.0, 50.0, 1.0]), None);
            brawl.fire(&mut stage, 0, GUN, Vec3::ZERO, ALONG);
            if is_speaker_gone {
                brawl.volleys[0].bullets[0].state = BulletState::Gone;
            }
            (0..2).for_each(|_| brawl.move_bodies(&mut stage));
            brawl.bursts.iter().map(|burst| burst.heard[0].is_some()).collect::<Vec<_>>()
        };
        assert_eq!((heard(false), heard(true)), (vec![true, true], vec![false]));
    }

    #[test]
    fn a_shot_spares_its_shooter_alone_also_while_the_players_meet_nobody() {
        let (mut stage, mut brawl) = someone_with(puppet());
        brawl.join(&mut stage, vec3(0.0, 40.0, 20.0));
        brawl.fighters.iter_mut().for_each(|fighter| fighter.set_collision(&mut stage, false));
        brawl.fire(&mut stage, 1, GUN, Vec3::ZERO, ALONG);
        assert_eq!(brawl.volleys[0].bullets[0].forward.mask, !(1 << brawl.fighters[1].own_layer));
    }

    #[test]
    fn a_map_that_came_on_after_a_shot_moves_after_it() {
        let hits = |is_map_first: bool| {
            let (mut stage, mut brawl) = someone_with(puppet());
            let wall = ground([0.0, 0.0, 1.5], [1.0, 50.0, 1.0]);
            if is_map_first {
                brawl.enter(&mut stage, &wall);
            }
            brawl.fire(&mut stage, 0, GUN, Vec3::ZERO, ALONG);
            if !is_map_first {
                brawl.enter(&mut stage, &wall);
            }
            brawl.levels.get_mut(&MAP).expect("the map").slides_to = Some(vec3(0.0, 0.0, 90.0));
            brawl.move_bodies(&mut stage);
            brawl.bursts.len()
        };
        assert_eq!((hits(true), hits(false)), (0, 1));
    }

    #[test]
    fn what_is_made_has_its_turn_rounded_once() {
        let (mut stage, mut brawl) = someone_with(puppet());
        let rounded = (1..40).map(|up| vec3(0.3, up as f32 * 0.1, 1.0)).filter(|toward| {
            brawl.volleys.clear();
            brawl.fire(&mut stage, 0, GUN, Vec3::ZERO, *toward);
            let (asked, made) = (look_along(*toward), brawl.volleys[0].root.rotation);
            assert_eq!(made, stored_rotation(asked));
            made != asked
        });
        assert!(rounded.count() > 0);
    }
}

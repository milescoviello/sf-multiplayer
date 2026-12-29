use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

use sf_maps::Hazard;
use sf_physics::math::{Quat, Transform, Vec3};
use sf_physics::unity::{Local, Object};
use sf_physics::{BodyId, Push, Scene, ShapeId, Shown, Touched};
use sf_stage::{Frame, Level, Luck, Stage};

use super::punch::Piece;
use super::rig::{UP, angle_degrees, length};
use super::{Event, Fighter, Means, Moment, PushKind, Statics};
use crate::PunchForce;
use crate::anatomy::{Anatomy, Limb};
use crate::blast::Blast;
use crate::check_for_ground_collision::{CheckForGroundCollision, Collision};
use crate::devices::{Bump, Device, Scorch};
use crate::levels::News;
use crate::loose::{Empty, Loose};
use crate::shaking::Camera;
use crate::shots::{Burst, Facet, Volley};

pub(crate) const FIRST_LAYER: u8 = 8;
const FORCE: f32 = 15.0;
const GUARDED: f32 = 0.5;
const DAMAGE: f32 = 1.5;
const BARE_HANDS: PunchForce = PunchForce { damage_multiplier: 1.0, force_multiplier: 1.0, unblockable: false };
const MOST_DAMAGE: f32 = 101.0;
const BETWEEN_HITS: f32 = 0.2;
const PARRY_FOR: f32 = 0.3;
const STUNNED_FOR: f32 = 1.5;
const SOONER_AFTER_A_HIT: f32 = 0.1;
const FLAT_ENOUGH: f32 = 70.0;
const UNIT: Vec3 = Vec3 { x: 1.0, y: 1.0, z: 1.0 };

#[derive(Clone, Copy, Debug)]
struct Unfinished {
    seconds: f32,
    made_before: u64,
}

#[derive(Clone, Debug)]
pub struct Brawl {
    pub anatomy: Anatomy,
    pub fighters: Vec<Fighter>,
    pub is_fight_on: bool,
    pub is_in_the_menu: bool,
    pub is_paused: bool,
    pub is_typing: bool,
    pub ends_with_the_last_one: bool,
    pub hands_weapons_over: bool,
    pub plays_as_guest: bool,
    pub hazards: BTreeMap<ShapeId, Hazard>,
    pub hazards_of_the_edges: BTreeMap<ShapeId, Hazard>,
    pub loose: BTreeMap<BodyId, Loose>,
    pub empties: BTreeMap<BodyId, Empty>,
    pub(crate) taken: Vec<BodyId>,
    pub volleys: Vec<Volley>,
    pub bursts: Vec<Burst>,
    pub facets: Vec<Facet>,
    pub(crate) volleys_fired: u64,
    pub random: fastrand::Rng,
    pub clock: f64,
    pub devices: BTreeMap<u64, Device>,
    pub levels: BTreeMap<u64, Level>,
    pub news: Vec<News>,
    pub blasts: Vec<Blast>,
    pub scorches: Vec<Scorch>,
    pub shakes: Vec<Vec3>,
    pub camera: Option<Camera>,
    pub time_scale: f32,
    pub makes_shared_things: bool,
    pub(crate) device_bodies: BTreeMap<BodyId, u64>,
    pub(crate) people: Arc<BTreeMap<BodyId, usize>>,
    pub(crate) devices_made: u64,
    pub(crate) levels_spawned: u64,
    pub lucks: VecDeque<Luck>,
    pub(crate) is_in_a_step: bool,
    pub(crate) frame_seconds: Option<f32>,
    unfinished: Option<Unfinished>,
    pub(crate) yet_to_begin: Vec<u64>,
    pub(crate) owners: BTreeMap<BodyId, (usize, Piece)>,
}

struct Touch {
    own: (usize, Piece),
    other: Option<BodyId>,
    speed: f32,
    at: Vec3,
}

impl Brawl {
    pub fn new(anatomy: Anatomy) -> Self {
        Self {
            anatomy,
            fighters: vec![],
            is_fight_on: true,
            is_in_the_menu: false,
            is_paused: false,
            is_typing: false,
            ends_with_the_last_one: false,
            hands_weapons_over: true,
            plays_as_guest: false,
            hazards: BTreeMap::new(),
            hazards_of_the_edges: BTreeMap::new(),
            loose: BTreeMap::new(),
            empties: BTreeMap::new(),
            taken: vec![],
            volleys: vec![],
            bursts: vec![],
            facets: vec![],
            volleys_fired: 0,
            random: fastrand::Rng::with_seed(0),
            clock: 0.0,
            devices: BTreeMap::new(),
            levels: BTreeMap::new(),
            news: vec![],
            blasts: vec![],
            scorches: vec![],
            shakes: vec![],
            camera: None,
            time_scale: 1.0,
            makes_shared_things: true,
            device_bodies: BTreeMap::new(),
            people: Arc::default(),
            devices_made: 0,
            lucks: VecDeque::new(),
            levels_spawned: 0,
            is_in_a_step: false,
            frame_seconds: None,
            unfinished: None,
            yet_to_begin: vec![],
            owners: BTreeMap::new(),
        }
    }

    pub fn join(&mut self, stage: &mut Stage, at: Vec3) -> Option<usize> {
        self.join_from(stage, at, at)
    }

    /// The joints keep the rounding of the place where a fighter was made, also when it is moved at once.
    pub fn join_from(&mut self, stage: &mut Stage, born_at: Vec3, at: Vec3) -> Option<usize> {
        let place = Transform { position: born_at, rotation: Quat::IDENTITY };
        let found = stage.add(&self.anatomy.tree, Some(place));
        let bodies: Vec<BodyId> = self.anatomy.nodes.iter().map(|node| found[*node]).collect::<Option<_>>()?;
        let free = self.fighters.iter().position(|fighter| fighter.bodies.is_empty());
        let index = free.unwrap_or(self.fighters.len());
        self.owners.extend(bodies.iter().zip(Limb::ALL).map(|(body, limb)| (*body, (index, Piece::Limb(limb)))));
        let layer = FIRST_LAYER + index as u8;
        for shape in stage.scene.shapes.iter_mut().filter(|shape| shape.body.is_some_and(|body| bodies.contains(&body)))
        {
            shape.layer = layer;
        }
        let local = |position| Local { position, rotation: Quat::IDENTITY, scale: UNIT };
        let holder = Object::new(local(Vec3::ZERO), [local(at)]);
        self.move_over(&mut stage.scene, &bodies, &holder);
        let mut fighter = Fighter::new(&self.anatomy, bodies, holder, layer, &mut stage.scene);
        fighter.lays_weapons_down = self.hands_weapons_over;
        match self.fighters.get_mut(index) {
            Some(place) => *place = fighter,
            None => self.fighters.push(fighter),
        }
        Some(index)
    }

    fn move_over(&self, scene: &mut Scene, bodies: &[BodyId], holder: &Object) {
        for (body, node) in bodies.iter().zip(&self.anatomy.nodes) {
            let place = Vec3::from_array(self.anatomy.tree.nodes[*node].position);
            let rotation = scene.bodies[*body].pose().rotation.normalized();
            scene.place(*body, &Transform { position: holder.point(place), rotation });
            scene.parents.insert(*body, holder.clone());
        }
    }

    pub fn leave(&mut self, stage: &mut Stage, index: usize) {
        self.fighters[index].let_go(stage);
        for body in std::mem::take(&mut self.fighters[index].bodies) {
            self.owners.remove(&body);
            stage.remove(body);
        }
    }

    pub fn step(&mut self, stage: &mut Stage) {
        self.move_bodies(stage);
        self.swing(stage);
    }

    pub fn move_bodies(&mut self, stage: &mut Stage) {
        let seconds = stage.scene.settings.step_seconds;
        stage.push();
        self.prepare_the_levels();
        self.levels.values_mut().for_each(|level| level.before_the_step(stage));
        let Self { time_scale, is_paused, is_typing, .. } = *self;
        for fighter in present(&mut self.fighters) {
            let statics = Statics { time_scale, is_paused, is_typing };
            fighter.before_the_step(&self.anatomy, &mut stage.scene, seconds, statics);
        }
        self.turn_the_empties_upright(&mut stage.scene);
        self.is_in_a_step = true;
        self.fly(stage);
        self.push_the_devices(stage);
        self.pull_into_the_holes(stage);
        self.is_in_a_step = false;
        let before: Vec<Vec3> = stage.scene.bodies.iter().map(|body| body.velocity).collect();
        self.shake_the_camera(&mut stage.scene);
        let volumes = self.volumes().into_iter();
        let volumes: Vec<_> = volumes
            .map(|own| {
                let inside = stage.scene.shapes_inside(&own.zone);
                (own, inside)
            })
            .collect();
        stage.scene.step();
        self.let_the_devices_follow(stage);
        for fighter in present(&mut self.fighters) {
            fighter.let_the_weapon_follow(&stage.scene, Shown::WhereTheBodyIs);
        }
        for reached in self.what_the_volumes_reach(&stage.scene, &volumes) {
            self.feel(&mut stage.scene, reached);
        }
        for made in std::mem::take(&mut self.yet_to_begin) {
            self.begin(stage, made);
        }
        self.tear_the_glue(stage);
        let bumps = self.collide(stage, &before);
        for bump in bumps {
            self.bump(stage, bump);
        }
        self.tell_the_devices_what_touched(stage, &before);
        self.levels.values_mut().for_each(|level| level.after_the_step(stage, &before));
        self.hear_the_levels(stage);
    }

    pub fn show_objects_between_steps(&mut self, stage: &mut Stage, share_of_a_step: f32) {
        if stage.scene.is_smoothing() {
            stage.scene.show_objects_between_steps(share_of_a_step);
            self.let_the_rest_follow(stage, Shown::BetweenSteps { share: share_of_a_step });
        }
    }

    pub fn put_objects_back_to_their_bodies(&mut self, stage: &mut Stage) {
        if stage.scene.is_smoothing() {
            stage.scene.put_objects_back_to_their_bodies();
            self.let_the_rest_follow(stage, Shown::WhereTheBodyIs);
        }
    }

    fn let_the_rest_follow(&mut self, stage: &Stage, shown: Shown) {
        for fighter in present(&mut self.fighters) {
            fighter.let_the_weapon_follow(&stage.scene, shown);
        }
        for level in self.levels.values_mut() {
            level.show(&stage.scene, shown);
        }
    }

    pub fn swing(&mut self, stage: &mut Stage) {
        let seconds = stage.scene.settings.step_seconds;
        for fighter in present(&mut self.fighters) {
            fighter.swing(&self.anatomy, &mut stage.scene, seconds);
        }
    }

    pub fn every_frame(&mut self, stage: &mut Stage, moment: Moment) {
        self.update(stage, moment);
        self.late_update(stage);
        self.end_of_frame(stage);
    }

    pub fn late_update(&mut self, stage: &mut Stage) {
        if let Some(Unfinished { seconds, made_before }) = self.unfinished {
            self.pass_the_late_update_of_new_devices(stage, seconds, made_before);
        }
        for fighter in present(&mut self.fighters) {
            fighter.carry_the_aim(&stage.scene);
        }
    }

    pub fn end_of_frame(&mut self, stage: &mut Stage) {
        let Some(Unfinished { seconds, .. }) = self.unfinished.take() else { return };
        self.frame_seconds = Some(seconds);
        self.end_the_frame_of_the_levels(stage);
        self.end_the_frame_of_the_devices(stage);
        self.frame_seconds = None;
    }

    pub fn update(&mut self, stage: &mut Stage, moment: Moment) {
        self.frame_seconds = Some(moment.seconds);
        self.clock += f64::from(moment.seconds);
        let (acts, made_before) = (self.lets_them_act(), self.devices_made);
        let frame = Frame { seconds: moment.seconds, unscaled_seconds: moment.real_seconds };
        self.pass_the_levels(stage, frame);
        for fighter in present(&mut self.fighters) {
            fighter.every_frame(&self.anatomy, stage, moment, acts, self.is_typing);
        }
        self.pass_the_loose(stage, moment.seconds);
        self.lay_down_what_was_tossed(stage);
        self.pass_the_shots(stage, moment.seconds);
        self.pass_the_devices(stage, frame, made_before);
        self.pass_the_glue(stage);
        for index in 0..self.fighters.len() {
            for (weapon, [from, toward]) in std::mem::take(&mut self.fighters[index].fired) {
                self.fire(stage, index, weapon, from, toward);
            }
        }
        self.note_the_weapons();
        self.aim_the_zones(stage);
        self.follow_the_ball(&stage.scene);
        self.unfinished = Some(Unfinished { seconds: moment.seconds, made_before });
        self.frame_seconds = None;
    }

    pub fn hurt(&mut self, stage: &mut Stage, target: usize, damage: f32, damager: Option<usize>) -> bool {
        let fighter = &mut self.fighters[target];
        let is_hurt = fighter.hurt(damage, damager);
        if fighter.is_disarmed {
            self.drop_the_weapon_of(stage, target);
        }
        is_hurt
    }

    fn drop_the_weapon_of(&mut self, stage: &mut Stage, target: usize) {
        let fighter = &mut self.fighters[target];
        fighter.drop_the_weapon(&self.anatomy, stage);
        self.loose.extend(fighter.tossed.take().map(|loose| (loose.body, loose)));
        self.note_the_weapons();
    }

    pub(crate) fn hurt_the_weapon_of(&mut self, stage: &mut Stage, target: usize, damage: f32) {
        if self.fighters[target].hurt_the_weapon(damage) {
            self.drop_the_weapon_of(stage, target);
        }
    }

    fn note_the_weapons(&mut self) {
        self.owners.retain(|_, (_, piece)| *piece != Piece::Weapon);
        for (index, fighter) in self.fighters.iter().enumerate() {
            let bodies = fighter.held.iter().flat_map(|held| &held.bodies);
            self.owners.extend(bodies.map(|body| (*body, (index, Piece::Weapon))));
        }
    }

    fn collide(&mut self, stage: &mut Stage, before: &[Vec3]) -> Vec<Bump> {
        let scene = &mut stage.scene;
        let mut bumps = Vec::new();
        let mut new = Vec::new();
        let mut collisions = Vec::new();
        let mut rushes = Vec::new();
        for Touched { shapes: (first, second), contacts, is_new } in scene.touches() {
            let mut shapes = [*first, *second];
            shapes.sort_by_key(|shape| scene.shapes[*shape].body);
            let flips = shapes[0] != *first;
            let normal = if flips { -contacts[0].normal } else { contacts[0].normal };
            let contact = &contacts[0];
            let bodies = shapes.map(|shape| scene.shapes[shape].body);
            let speed = |body: Option<BodyId>| body.map_or(Vec3::ZERO, |body| before[body]);
            let rush = speed(bodies[0]) - speed(bodies[1]);
            if *is_new {
                for (own, other, rush) in [(0, 1, rush), (1, 0, -rush)] {
                    let thing = bodies[own].filter(|thing| self.loose.contains_key(thing));
                    rushes.extend(thing.map(|thing| (thing, bodies[other], rush)));
                    let made = bodies[own].and_then(|body| Some((body, *self.device_bodies.get(&body)?)));
                    bumps.extend(made.map(|(body, device)| Bump { device, body, other: bodies[other] }));
                }
            }
            let speed = length(rush);
            for (own, other, normal) in [(0, 1, normal), (1, 0, -normal)] {
                let Some(own) = bodies[own].and_then(|body| self.owners.get(&body).copied()) else { continue };
                let owner_of_other = bodies[other].and_then(|body| self.owners.get(&body));
                if owner_of_other.is_some_and(|(fighter, _)| *fighter == own.0) {
                    continue;
                }
                if *is_new {
                    new.push(Touch { own, other: bodies[other], speed, at: contact.point });
                }
                let shape = shapes[other];
                let (index, Piece::Limb(limb)) = own else { continue };
                if *is_new && owner_of_other.is_none() && limb.is_a_knee() && angle_degrees(UP, normal) <= FLAT_ENOUGH {
                    self.fighters[index].events.push(Event::Stamped(contact.point));
                }
                let collision = Collision {
                    limb,
                    hazard: self.hazards.get(&shape).copied(),
                    belongs_to_a_controller: owner_of_other.is_some()
                        || bodies[other].is_some_and(|body| self.snake_with(body).is_some()),
                    layer: scene.shapes[shape].layer,
                    normal,
                    point: contact.point,
                };
                collisions.push((index, collision));
            }
        }
        let takes_damage = self.takes_damage();
        for (fighter, collision) in collisions {
            CheckForGroundCollision::collide(&mut self.fighters[fighter], scene, &collision, takes_damage);
        }
        for touch in new {
            if let Some(thing) = touch.other.filter(|thing| self.loose.contains_key(thing)) {
                self.reach_for(stage, touch.own.0, thing);
            }
            self.strike(stage, &touch);
        }
        for (body, other, rush) in rushes {
            self.hit_with_the_loose(stage, body, other, rush);
        }
        bumps
    }

    fn strike(&mut self, stage: &mut Stage, touch: &Touch) {
        const LEAST_SPEED: f32 = 5.0;
        let (index, piece) = touch.own;
        let Some(hit) = touch.other else { return };
        let me = &mut self.fighters[index];
        let blow = match piece {
            Piece::Limb(limb) => limb.can_hit().then_some(BARE_HANDS),
            Piece::Weapon => me.armament(&self.anatomy).and_then(|armament| armament.blade),
        };
        let Some(blow) = blow.filter(|_| touch.speed >= LEAST_SPEED && me.is_hitting()) else { return };
        let struck = self.owners.get(&hit).copied();
        if struck.is_none() && self.snake_with(hit).is_some() {
            return self.strike_a_snake(&mut stage.scene, touch.own, hit, blow);
        }
        let me = &mut self.fighters[index];
        if !me.fists.is_first_hit(struck.map(|(target, _)| target), hit) {
            return;
        }
        let toward = me.aim.forward;
        let acts = !me.is_moved_elsewhere();
        let Some((target, struck)) = struck else {
            slow_down(&mut stage.scene, hit);
            if acts {
                knock(&mut stage.scene, hit, toward * FORCE * blow.force_multiplier * 100.0);
            }
            return;
        };
        let Ok([me, other]) = self.fighters.get_disjoint_mut([index, target]) else { return };
        let is_guarded = other.block.is_up && !blow.unblockable && other.guards_against(toward);
        let force = if is_guarded { FORCE * GUARDED } else { FORCE };
        let mut pushes = Vec::new();
        if blow.unblockable || !other.block.is_up && other.block.since_start > PARRY_FOR {
            slow_down(&mut stage.scene, hit);
            pushes.push((target, struck, toward * force * blow.force_multiplier * 100.0));
        }
        if *me.fists.since_hit(piece) > BETWEEN_HITS {
            me.shakes.push(toward * force * 0.01);
            if is_guarded && other.block.since_start < PARRY_FOR {
                me.fists.since_attack = -STUNNED_FOR;
                if acts {
                    let force = -toward * force * 1000.0;
                    knock(&mut stage.scene, me.body(Limb::Torso), force);
                    me.events.push(Event::Blocked { target, force });
                }
            } else if !blow.unblockable && other.clashes_with(me) {
                me.events.push(Event::Clashed { target, at: touch.at, with: piece });
                knock(&mut stage.scene, me.body(Limb::Torso), toward * -force * blow.force_multiplier * 200.0);
            } else {
                *me.fists.since_hit(piece) = 0.0;
                me.fists.since_attack = SOONER_AFTER_A_HIT;
                if acts {
                    me.shakes.push(toward * force * 0.02);
                    me.events.push(Event::Struck { with: piece });
                }
                (me.info.since_grounded, me.standing.gravity, other.standing.gravity) = (0.0, 0.0, 0.0);
                let torso = Piece::Limb(Limb::Torso);
                pushes.push((target, torso, toward * force * blow.force_multiplier * other.weakness * 200.0));
                pushes.push((index, torso, toward * force * 100.0));
                let damage = (force * DAMAGE * blow.damage_multiplier).min(MOST_DAMAGE);
                if struck == Piece::Weapon {
                    self.hurt_the_weapon_of(stage, target, damage);
                } else if acts {
                    self.wound(index, target, damage, Means::Punch, Some((touch.at, toward)));
                }
            }
        }
        if acts {
            for (fighter, piece, force) in pushes {
                self.push(&mut stage.scene, index, (fighter, piece), force);
            }
        }
    }

    fn strike_a_snake(&mut self, scene: &mut Scene, (index, piece): (usize, Piece), hit: BodyId, blow: PunchForce) {
        let Some((snake, _)) = self.snake_with(hit) else { return };
        let (Some(torso), weakness) = (snake.torso, snake.weakness) else { return };
        let me = &mut self.fighters[index];
        if !me.fists.is_first_hit(None, torso) {
            return;
        }
        let (toward, acts) = (me.aim.forward, !me.is_moved_elsewhere());
        slow_down(scene, hit);
        if acts {
            knock(scene, hit, toward * FORCE * blow.force_multiplier * 100.0);
        }
        if *me.fists.since_hit(piece) <= BETWEEN_HITS {
            return;
        }
        *me.fists.since_hit(piece) = 0.0;
        me.fists.since_attack = SOONER_AFTER_A_HIT;
        (me.info.since_grounded, me.standing.gravity) = (0.0, 0.0);
        me.shakes.push(toward * FORCE * 0.01);
        if acts {
            me.shakes.push(toward * FORCE * 0.02);
            let damage = (FORCE * DAMAGE * blow.damage_multiplier).min(MOST_DAMAGE);
            self.hurt_the_snake(hit, |_| damage);
            knock(scene, torso, toward * FORCE * blow.force_multiplier * weakness * 200.0);
            self.push(scene, index, (index, Piece::Limb(Limb::Torso)), toward * FORCE * 100.0);
        }
    }

    pub(crate) fn wound(&mut self, by: usize, target: usize, damage: f32, means: Means, spatter: Option<(Vec3, Vec3)>) {
        if self.takes_damage() && self.fighters[target].hurt(damage, Some(by)) {
            let kills = self.fighters[target].health <= 0.0;
            self.fighters[by].events.push(Event::Hit { target, damage, kills, means, spatter });
        }
    }

    fn push(&mut self, scene: &mut Scene, by: usize, (fighter, piece): (usize, Piece), force: Vec3) {
        match piece {
            Piece::Limb(limb) => {
                knock(scene, self.fighters[fighter].body(limb), force);
                let kind = PushKind::Impulse;
                self.fighters[by].events.push(Event::Pushed { fighter, limb, force, kind });
            }
            Piece::Weapon => {
                if let Some(held) = &self.fighters[fighter].held {
                    knock(scene, held.body(), force);
                }
            }
        }
    }
}

fn present(fighters: &mut [Fighter]) -> impl Iterator<Item = &mut Fighter> {
    fighters.iter_mut().filter(|fighter| !fighter.bodies.is_empty())
}

pub(super) fn knock(scene: &mut Scene, body: BodyId, impulse: Vec3) {
    scene.bodies[body].shove(impulse, Push::Impulse);
}

fn slow_down(scene: &mut Scene, body: BodyId) {
    const LIGHT: f32 = 300.0;
    const KEPT_BY_LIGHT_THINGS: f32 = 0.3;
    if 1.0 / scene.bodies[body].inverse_mass < LIGHT {
        scene.bodies[body].velocity *= KEPT_BY_LIGHT_THINGS;
    }
}

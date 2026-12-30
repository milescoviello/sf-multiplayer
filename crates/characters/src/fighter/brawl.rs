use std::collections::{BTreeMap, VecDeque};
use std::sync::Arc;

use sf_maps::{Hazard, UnityRandom};
use sf_physics::math::{Quat, Transform, Vec3};
use sf_physics::unity::{Local, Object};
use sf_physics::{BodyId, BodyReference, Push, Scene, ShapeId, Shown, Touched};
use sf_stage::{Frame, Level, Luck, Stage};

use super::rig::{UP, angle_degrees, length};
use super::{Event, Fighter, Moment, Piece, PushKind, Statics};
use crate::Fighting;
use crate::anatomy::{Anatomy, Limb};
use crate::body_part::BodyPart;
use crate::check_for_ground_collision::{CheckForGroundCollision, Collision};
use crate::devices::{Bump, Device, Scorch};
use crate::explosion::Blast;
use crate::health_handler::HealthOptions;
use crate::levels::News;
use crate::loose::{Empty, Loose};
use crate::punch_force::{self, PunchForce};
use crate::saw::SawState;
use crate::shaking::Camera;
use crate::shots::{Burst, Volley};
use crate::weapon_pick_up::WeaponPickUp;

pub(crate) const FIRST_LAYER: u8 = 8;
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
    pub is_network_match: bool,
    pub seats: usize,
    pub health_options: HealthOptions,
    pub picks_up_with_full_hands: bool,
    pub plays_as_guest: bool,
    pub hazards: BTreeMap<ShapeId, Hazard>,
    pub loose: BTreeMap<BodyId, Loose>,
    pub empties: BTreeMap<BodyId, Empty>,
    pub(crate) taken: Vec<BodyId>,
    pub volleys: Vec<Volley>,
    pub(crate) shots_hit: Vec<ShapeId>,
    shells_fly_for: f32,
    pub(crate) new_shells_fly_for: f32,
    pub bursts: Vec<Burst>,
    pub(crate) volleys_fired: u64,
    pub random: fastrand::Rng,
    pub unity_random: UnityRandom,
    pub spawned_weapons: Vec<BodyReference>,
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
    pub(crate) piece_damagers: BTreeMap<(u64, usize), usize>,
    pub(crate) people: Arc<BTreeMap<BodyId, usize>>,
    pub(crate) devices_made: u64,
    pub(crate) levels_spawned: u64,
    pub(crate) killing_floors: Vec<usize>,
    pub lucks: VecDeque<Luck>,
    pub(crate) is_in_a_step: bool,
    pub(crate) frame_seconds: Option<f32>,
    pub(crate) delta_time: f32,
    unfinished: Option<Unfinished>,
    pub(crate) yet_to_begin: Vec<u64>,
    pub(crate) owners: BTreeMap<BodyId, (usize, Piece)>,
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
            is_network_match: false,
            seats: 0,
            health_options: HealthOptions::default(),
            picks_up_with_full_hands: false,
            plays_as_guest: false,
            hazards: BTreeMap::new(),
            loose: BTreeMap::new(),
            empties: BTreeMap::new(),
            taken: vec![],
            volleys: vec![],
            shots_hit: vec![],
            shells_fly_for: 0.0,
            new_shells_fly_for: 0.0,
            bursts: vec![],
            volleys_fired: 0,
            random: fastrand::Rng::with_seed(0),
            unity_random: UnityRandom::new(0),
            spawned_weapons: vec![],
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
            piece_damagers: BTreeMap::new(),
            people: Arc::default(),
            devices_made: 0,
            lucks: VecDeque::new(),
            levels_spawned: 0,
            killing_floors: vec![],
            is_in_a_step: false,
            frame_seconds: None,
            delta_time: 0.0,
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
        fighter.is_network_match = self.is_network_match;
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
        Fighting::dissarm(&mut self.fighters[index], stage);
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
        self.shake_the_camera(&mut stage.scene);
        self.turn_the_camera_back(&mut stage.scene);
        self.prepare_the_levels();
        self.levels.values_mut().for_each(|level| level.before_the_step(stage));
        let statics = self.statics();
        for fighter in present(&mut self.fighters) {
            fighter.before_the_step(&self.anatomy, &mut stage.scene, seconds, statics);
        }
        self.turn_the_empties_upright(&mut stage.scene);
        self.is_in_a_step = true;
        self.fly(stage);
        self.hear_the_shakes_of_the_levels();
        self.push_the_devices(stage);
        self.shake_the_camera(&mut stage.scene);
        self.update_the_black_holes(stage);
        self.hear_the_shakes_of_the_levels();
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
        for level in self.levels.values_mut().filter(|level| level.has_trigger_damages()) {
            level.follow_the_bodies(stage);
        }
        for fighter in present(&mut self.fighters) {
            fighter.let_the_weapon_follow(&stage.scene, Shown::WhereTheBodyIs);
        }
        for reached in self.what_the_volumes_reach(&stage.scene, &volumes) {
            self.feel(stage, reached);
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
            Fighting::go_on_punching(fighter, &self.anatomy, stage, seconds);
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
            fighter.late_update(&self.anatomy, stage);
        }
        self.pass_the_late_update_of_the_snakes();
    }

    /// The shells that shots throw out bounce off the world. They look for it at the end of a frame, from the one after the
    /// shot on, and the engine brings its list of shapes up to date for them.
    fn let_the_shells_cast_their_rays(&mut self, scene: &mut Scene) {
        if self.shells_fly_for > 0.0 {
            scene.update_who_was_placed();
        }
        self.shells_fly_for = self.shells_fly_for.max(std::mem::take(&mut self.new_shells_fly_for));
    }

    pub fn end_of_frame(&mut self, stage: &mut Stage) {
        self.let_the_shells_cast_their_rays(&mut stage.scene);
        let Some(Unfinished { seconds, .. }) = self.unfinished.take() else { return };
        self.frame_seconds = Some(seconds);
        present(&mut self.fighters).for_each(Fighter::end_of_frame);
        self.end_the_frame_of_the_levels(stage);
        self.end_the_frame_of_the_devices(stage);
        self.frame_seconds = None;
    }

    pub fn update(&mut self, stage: &mut Stage, moment: Moment) {
        (self.frame_seconds, self.delta_time) = (Some(moment.seconds), moment.seconds);
        self.clock += f64::from(moment.seconds);
        self.shells_fly_for -= moment.seconds;
        let (acts, made_before) = (self.lets_them_act(), self.devices_made);
        let frame = Frame { seconds: moment.seconds, unscaled_seconds: moment.real_seconds };
        self.pass_the_levels(stage, frame);
        self.pass_the_killing_floors(stage);
        for index in 0..self.fighters.len() {
            let statics = self.statics();
            if !self.fighters[index].bodies.is_empty() {
                self.fighters[index].every_frame(&self.anatomy, stage, moment, acts, &statics);
            }
        }
        self.pass_the_loose(stage, moment.seconds);
        self.lay_down_what_was_tossed(stage);
        self.pass_the_shots(stage, moment.seconds);
        self.pass_the_devices(stage, frame, made_before);
        self.pass_the_glue(stage);
        let fired_by_updates: Vec<usize> = self.fighters.iter().map(|fighter| fighter.fired.len()).collect();
        for fighter in present(&mut self.fighters) {
            fighter.resume_coroutines(&self.anatomy, stage, moment.seconds);
        }
        for (index, fired_by_its_update) in fired_by_updates.into_iter().enumerate() {
            for (turn, (weapon, [from, toward])) in
                std::mem::take(&mut self.fighters[index].fired).into_iter().enumerate()
            {
                self.fire(stage, index, weapon, from, toward);
                if turn < fired_by_its_update {
                    self.start_the_newest_shot(stage);
                }
            }
        }
        self.note_the_weapons();
        self.aim_the_zones(stage);
        self.follow_the_ball(&stage.scene);
        self.unfinished = Some(Unfinished { seconds: moment.seconds, made_before });
        self.frame_seconds = None;
    }

    pub fn hand_over(&mut self, stage: &mut Stage, player: usize, weapon: usize) {
        let fighter = &mut self.fighters[player];
        Fighting::pick_up_weapon(fighter, &self.anatomy, stage, weapon, self.delta_time);
        fighter.held.iter_mut().for_each(|held| held.waits_for_the_next_frame = false);
        self.lay_down_what_was_tossed(stage);
        self.note_the_weapons();
        self.aim_the_zones(stage);
    }

    pub(crate) fn statics(&self) -> Statics {
        Statics {
            time_scale: self.time_scale,
            time: self.clock as f32,
            is_paused: self.is_paused,
            is_typing: self.is_typing,
            is_network_match: self.is_network_match,
            can_die: self.takes_damage(),
            health: self.health_options,
        }
    }

    pub(crate) fn wearer_of(&self, shell: ShapeId) -> Option<(usize, &SawState)> {
        let mut saws = self.fighters.iter().map(|own| own.held.as_ref()?.saw.as_ref()).enumerate();
        saws.find_map(|(index, saw)| Some((index, saw.filter(|saw| saw.has_shell(shell))?)))
    }

    pub(crate) fn note_the_weapons(&mut self) {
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
        let mut stays = Vec::new();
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
                let Some(own_body) = bodies[own] else { continue };
                let Some(own) = self.owners.get(&own_body).copied() else { continue };
                let owner_of_other = bodies[other].and_then(|body| self.owners.get(&body));
                if owner_of_other.is_some_and(|(fighter, _)| *fighter == own.0) {
                    continue;
                }
                if *is_new {
                    new.push(punch_force::Collision {
                        own,
                        own_body,
                        other: bodies[other],
                        other_layer: scene.shapes[shapes[other]].layer,
                        relative_velocity: speed,
                        at: contact.point,
                    });
                } else {
                    stays.extend(bodies[other].map(|other| (own_body, other)));
                }
                let shape = shapes[other];
                let (index, Piece::Limb(limb)) = own else { continue };
                let wearer = self.wearer_of(shape);
                let hazard = self.hazards.get(&shape).copied().or_else(|| wearer?.1.hazard());
                let belongs_to_a_player = owner_of_other.is_some() || wearer.is_some();
                if *is_new && !belongs_to_a_player && limb.is_a_knee() && angle_degrees(UP, normal) <= FLAT_ENOUGH {
                    self.fighters[index].events.push(Event::Stamped(contact.point));
                }
                let collision = Collision {
                    limb,
                    hazard,
                    belongs_to_a_controller: belongs_to_a_player
                        || bodies[other].is_some_and(|body| self.snake_with(body).is_some()),
                    layer: scene.shapes[shape].layer,
                    normal,
                    point: contact.point,
                };
                collisions.push((index, collision));
            }
        }
        for (fighter, collision) in collisions {
            CheckForGroundCollision::collide(self, stage, fighter, &collision);
        }
        for (body, other) in stays {
            BodyPart::on_collision_stay(self, stage, body, other);
        }
        for touch in new {
            if let Some(thing) = touch.other.filter(|thing| self.is_a_weapon_to_pick_up(*thing)) {
                BodyPart::on_collision_enter(self, stage, touch.own.0, thing);
            }
            PunchForce::on_collision_enter(self, stage, &touch);
        }
        for (body, other, rush) in rushes {
            WeaponPickUp::on_collision_enter(self, stage, body, other, rush);
        }
        bumps
    }

    pub(crate) fn push_all(&mut self, scene: &mut Scene, by: usize, pushes: Vec<(usize, Piece, Vec3)>) {
        if self.fighters[by].controller.has_control {
            for (fighter, piece, force) in pushes {
                self.push(scene, by, (fighter, piece), force);
            }
        }
    }

    pub(crate) fn push(&mut self, scene: &mut Scene, by: usize, (fighter, piece): (usize, Piece), force: Vec3) {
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

pub(crate) fn knock(scene: &mut Scene, body: BodyId, impulse: Vec3) {
    scene.bodies[body].shove(impulse, Push::Impulse);
}

use std::collections::{BTreeMap, VecDeque};
use std::ops::Range;
use std::sync::Arc;

use sf_maps::Hazard;
use sf_physics::math::{Quat, Transform, Vec3};
use sf_physics::unity::{Local, Object};
use sf_physics::{BodyId, BodyReference, Push, Scene, ShapeId, Shown, Touched};
use sf_stage::{Frame, Level, Luck, People, Side, Stage, Touch};

use super::rig::length;
use super::{Event, Fighter, Moment, Piece, PushKind, Statics};
use crate::anatomy::{Anatomy, Limb};
use crate::body_part::BodyPart;
use crate::check_for_ground_collision::{CheckForGroundCollision, Collision};
use crate::devices::{Bump, Device, Scorch};
use crate::explosion::Blast;
use crate::foot_dust::FootDust;
use crate::health_handler::HealthOptions;
use crate::levels::{News, Thing};
use crate::loose::{Empty, Loose};
use crate::network::SnakeShot;
use crate::punch_force::{self, PunchForce};
use crate::saw::SawState;
use crate::scenes::Shrinks;
use crate::shaking::Camera;
use crate::shots::{Burst, Volley};
use crate::stay_in_dimension::StayInDimension;
use crate::steam_stats_and_achievements::{EAchievement, SteamStatsAndAchievements};
use crate::weapon::Fired;
use crate::weapon_pick_up::WeaponPickUp;
use crate::{EndOfTheRound, Fighting, START};

pub(crate) const FIRST_LAYER: u8 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Whose {
    Held(usize),
    Lying(BodyId),
    Device(u64),
    AllThatShrinks,
}
const UNIT: Vec3 = Vec3 { x: 1.0, y: 1.0, z: 1.0 };

#[derive(Clone, Debug)]
struct Unfinished {
    seconds: f32,
    realtime_seconds: f32,
    made_before: u64,
    updated_levels: Vec<u64>,
}

#[derive(Clone, Debug)]
pub struct Brawl {
    pub anatomy: Anatomy,
    pub fighters: Vec<Fighter>,
    pub is_fight_on: bool,
    pub is_in_the_menu: bool,
    pub is_paused: bool,
    pub is_play_testing: bool,
    pub pause_time: f32,
    pub is_typing: bool,
    pub ends_with_the_last_one: bool,
    pub end_of_the_round: EndOfTheRound,
    pub realtime_seconds: Option<f32>,
    pub seats: usize,
    pub health_options: HealthOptions,
    pub picks_up_with_full_hands: bool,
    pub hazards: BTreeMap<ShapeId, Hazard>,
    pub loose: BTreeMap<BodyId, Loose>,
    pub empties: BTreeMap<BodyId, Empty>,
    pub(crate) taken: Vec<BodyId>,
    pub volleys: Vec<Volley>,
    pub(crate) shots_hit: Vec<ShapeId>,
    shells_fly_for: f32,
    pub(crate) new_shells_fly_for: f32,
    pub bursts: Vec<Burst>,
    pub snake_shots: Vec<SnakeShot>,
    pub new_snake_targets: Vec<(u64, Option<usize>)>,
    pub(crate) volleys_fired: u64,
    pub spawned_weapons: Vec<BodyReference>,
    pub clock: f64,
    pub time_since_level_load: f32,
    pub steam_stats: SteamStatsAndAchievements,
    pub connected_players: Vec<Option<usize>>,
    pub devices: BTreeMap<u64, Device>,
    pub levels: BTreeMap<u64, Level>,
    pub news: Vec<News>,
    pub blasts: Vec<Blast>,
    pub scorches: Vec<Scorch>,
    pub shakes: Vec<Vec3>,
    pub(crate) vanishing: Vec<Shrinks>,
    punch_turns: u64,
    pub camera: Option<Camera>,
    pub time_scale: f32,
    pub(crate) device_bodies: BTreeMap<BodyId, u64>,
    pub(crate) piece_damagers: BTreeMap<(u64, usize), usize>,
    pub(crate) people: Arc<People>,
    pub(crate) devices_made: u64,
    pub(crate) shrinks_since: Option<u64>,
    pub(crate) levels_spawned: u64,
    pub(crate) killing_floors: Vec<usize>,
    pub lucks: VecDeque<Luck>,
    pub(crate) is_in_a_step: bool,
    pub(crate) is_updating: bool,
    pub(crate) frame_seconds: Option<f32>,
    pub(crate) delta_time: f32,
    unfinished: Option<Unfinished>,
    pub(crate) yet_to_begin: Vec<Thing>,
    pub(crate) owners: BTreeMap<BodyId, (usize, Piece)>,
}

pub struct Underway {
    moment: Moment,
    pause_time: f32,
    acts: bool,
    made_before: u64,
    volleys_before: u64,
    updated_levels: Vec<u64>,
}

impl Underway {
    fn frame(&self) -> Frame {
        let Moment { seconds, real_seconds } = self.moment;
        Frame { seconds, unscaled_seconds: real_seconds, pause_time: self.pause_time }
    }
}

impl Brawl {
    pub fn new(anatomy: Anatomy) -> Self {
        Self {
            anatomy,
            fighters: vec![],
            is_fight_on: true,
            is_in_the_menu: false,
            is_paused: false,
            is_play_testing: false,
            pause_time: 1.0,
            is_typing: false,
            ends_with_the_last_one: false,
            end_of_the_round: EndOfTheRound::default(),
            realtime_seconds: None,
            seats: 0,
            health_options: HealthOptions::default(),
            picks_up_with_full_hands: false,
            hazards: BTreeMap::new(),
            loose: BTreeMap::new(),
            empties: BTreeMap::new(),
            taken: vec![],
            volleys: vec![],
            shots_hit: vec![],
            shells_fly_for: 0.0,
            new_shells_fly_for: 0.0,
            bursts: vec![],
            snake_shots: vec![],
            new_snake_targets: vec![],
            volleys_fired: 0,
            spawned_weapons: vec![],
            clock: 0.0,
            time_since_level_load: 0.0,
            steam_stats: SteamStatsAndAchievements::default(),
            connected_players: vec![],
            devices: BTreeMap::new(),
            levels: BTreeMap::new(),
            news: vec![],
            blasts: vec![],
            scorches: vec![],
            shakes: vec![],
            vanishing: vec![],
            punch_turns: 0,
            camera: None,
            time_scale: 1.0,
            device_bodies: BTreeMap::new(),
            piece_damagers: BTreeMap::new(),
            people: Arc::default(),
            devices_made: 0,
            shrinks_since: None,
            lucks: VecDeque::new(),
            levels_spawned: 0,
            killing_floors: vec![],
            is_in_a_step: false,
            is_updating: false,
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
        for longest in &self.anatomy.random_durations {
            stage.random.between(0.0, *longest);
        }
        let free = self.fighters.iter().position(|fighter| fighter.bodies.is_empty());
        let index = free.unwrap_or(self.fighters.len());
        self.owners.extend(bodies.iter().zip(Limb::ALL).map(|(body, limb)| (*body, (index, Piece::Limb(limb)))));
        let layer = FIRST_LAYER + index as u8;
        for shape in stage.scene.shapes.iter_mut().filter(|shape| shape.body.is_some_and(|body| bodies.contains(&body)))
        {
            shape.layer = layer;
        }
        for body in &bodies {
            stage.scene.bodies[*body].layer = layer;
        }
        let local = |position| Local { position, rotation: Quat::IDENTITY, scale: UNIT };
        let holder = Object::new(local(Vec3::ZERO), [local(at)]);
        self.move_over(&mut stage.scene, &bodies, &holder);
        let mut fighter = Fighter::new(&self.anatomy, bodies, holder, layer, &mut stage.scene);
        fighter.controller.start(stage.side.is_online());
        StayInDimension::OF_THE_HIP.late_update(&fighter, &self.anatomy, stage);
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

    /// Unity finds what was made last first, which decides who is left when several die at once.
    pub(crate) fn newest_first(&self) -> Vec<usize> {
        let here = self.fighters.iter().enumerate().filter(|(_, fighter)| fighter.is_here());
        let mut here: Vec<_> = here.map(|(index, fighter)| (fighter.bodies[0], index)).collect();
        here.sort_unstable();
        here.into_iter().rev().map(|(_, index)| index).collect()
    }

    pub fn leave(&mut self, stage: &mut Stage, index: usize) {
        self.switch_off(stage, index);
        self.fighters[index].bodies.clear();
    }

    pub fn switch_off(&mut self, stage: &mut Stage, index: usize) {
        let fighter = &mut self.fighters[index];
        Fighting::dissarm(fighter, stage);
        fighter.is_active = false;
        for body in &fighter.bodies {
            self.owners.remove(body);
            stage.remove(*body);
        }
    }

    pub fn step(&mut self, stage: &mut Stage) {
        self.move_bodies(stage);
        self.go_on_after_the_step(stage);
    }

    pub fn move_bodies(&mut self, stage: &mut Stage) {
        let seconds = stage.scene.settings.step_seconds;
        stage.push();
        self.shake_the_camera(&mut stage.scene);
        self.turn_the_camera_back(&mut stage.scene);
        self.prepare_the_levels();
        let statics = self.statics(stage.side);
        for fighter in present(&mut self.fighters) {
            fighter.before_the_step(&self.anatomy, stage, seconds, statics);
        }
        self.turn_the_empties_upright(&mut stage.scene);
        self.is_in_a_step = true;
        self.update_maps_shots_and_devices(stage);
        self.hear_the_shakes_of_the_levels();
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
        self.levels.values_mut().for_each(|level| level.follow_the_bodies(stage));
        for fighter in present(&mut self.fighters) {
            fighter.let_the_weapon_follow(&stage.scene);
        }
        for reached in self.what_the_volumes_reach(&stage.scene, &volumes) {
            self.feel(stage, reached);
            self.hear_the_shakes_of_the_fighters();
        }
        self.tear_the_glue(stage);
        self.collide(stage, &before);
        self.hear_the_devices(stage);
        self.hear_the_levels(stage);
        self.is_in_a_step = false;
        self.begin_what_was_made(stage);
    }

    fn remove_what_leaves(&mut self, stage: &mut Stage) {
        self.levels.values_mut().for_each(|level| level.remove_what_leaves(stage));
        self.devices.values_mut().for_each(|device| device.level.remove_what_leaves(stage));
        self.hear_the_devices(stage);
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
            fighter.show_the_smoothed_weapon(&stage.scene, shown);
        }
        let devices = self.devices.values_mut().map(|device| &mut device.level);
        for level in self.levels.values_mut().chain(devices) {
            level.show(&stage.scene, shown);
        }
    }

    /// Unity goes on with what waits for the end of a step in the order in which it began to wait.
    /// The engine first starts what a step made, then goes on with the punches and last removes what was destroyed.
    pub fn go_on_after_the_step(&mut self, stage: &mut Stage) {
        let seconds = stage.scene.settings.step_seconds;
        self.queue_the_punches();
        let punches = self.fighters.iter().enumerate().filter(|(_, fighter)| fighter.is_here());
        let mut turns: Vec<(Option<u64>, usize)> = punches
            .flat_map(|(index, fighter)| fighter.fighting.punches.iter().map(move |punch| (punch.turn, index)))
            .collect();
        turns.sort_unstable();
        for (_, index) in turns {
            Fighting::go_on_with_the_first_punch(&mut self.fighters[index], &self.anatomy, stage, seconds);
            self.queue_the_punches();
            self.hear_the_shakes_of_the_fighters();
        }
        self.remove_what_leaves(stage);
        self.shake_the_camera(&mut stage.scene);
    }

    /// The engine updates what comes on later behind everything that is on already, so the weapon of one player waits for
    /// the scripts of all of them, and a weapon that was dropped for another one goes before that. What a script makes
    /// has its first update in the next frame.
    fn order_of_updates(&self, devices_made_before: u64) -> Vec<Whose> {
        let fighters = self.fighters.iter().enumerate();
        let held = fighters.filter_map(|(index, fighter)| Some((fighter.held.as_ref()?.turn, Whose::Held(index))));
        let lying = self.loose.iter().map(|(body, loose)| (loose.turn, Whose::Lying(*body)));
        let devices = self.devices.range(..=devices_made_before);
        let devices = devices.map(|(id, device)| (device.level.turn, Whose::Device(*id)));
        let shrinking = self.shrinks_since.map(|turn| (turn, Whose::AllThatShrinks));
        let mut turns: Vec<(u64, Whose)> = held.chain(lying).chain(devices).chain(shrinking).collect();
        turns.sort_unstable_by_key(|(turn, _)| *turn);
        turns.into_iter().map(|(_, whose)| whose).collect()
    }

    fn update_weapons_and_devices(&mut self, stage: &mut Stage, frame: Frame, devices_made_before: u64) {
        let seconds = frame.seconds;
        for whose in self.order_of_updates(devices_made_before) {
            match whose {
                Whose::Held(index) => {
                    self.fighters[index].update_the_weapon(&self.anatomy, stage, seconds);
                    self.hear_the_shakes_of_the_fighters();
                }
                Whose::Lying(body) => {
                    self.loose.get_mut(&body).into_iter().for_each(|loose| loose.update(stage, seconds));
                }
                Whose::Device(id) => self.pass_the_device(stage, frame, id),
                Whose::AllThatShrinks => self.go_on_shrinking(stage, seconds),
            }
        }
    }

    fn queue_the_punches(&mut self) {
        let punches = self.fighters.iter_mut().flat_map(|fighter| &mut fighter.fighting.punches);
        for punch in punches.filter(|punch| punch.turn.is_none()) {
            punch.turn = Some(self.punch_turns);
            self.punch_turns += 1;
        }
    }

    pub fn every_frame(&mut self, stage: &mut Stage, moment: Moment) {
        self.update(stage, moment);
        self.go_on_grabbing(stage, 0..u64::MAX);
        self.resume_coroutines(stage);
        self.late_update(stage);
        self.end_of_frame(stage);
    }

    pub fn late_update(&mut self, stage: &mut Stage) {
        if let Some(Unfinished { seconds, made_before, updated_levels, .. }) = self.unfinished.clone() {
            self.frame_seconds = Some(seconds);
            self.go_on_with_the_levels(stage, &updated_levels);
            self.frame_seconds = None;
            self.pass_the_late_update_of_new_devices(stage, seconds, made_before);
        }
        for fighter in present(&mut self.fighters) {
            fighter.late_update(&self.anatomy, stage);
        }
        self.pass_the_late_update_of_the_snakes();
        self.aim_the_zones(stage);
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
        self.go_on_firing_packages(stage);
        for (index, fired) in self.shots_just_fired() {
            self.fire_what_was_shot(stage, index, fired);
        }
        self.note_the_weapons();
        self.frame_seconds = None;
    }

    pub fn update(&mut self, stage: &mut Stage, moment: Moment) {
        let underway = self.start_the_update(stage, moment);
        for index in 0..self.fighters.len() {
            self.update_up_to_the_controller(stage, index, &underway);
            self.update_from_the_controller_on(stage, index, &underway);
        }
        self.finish_the_update(stage, underway);
    }

    pub fn start_the_update(&mut self, stage: &mut Stage, moment: Moment) -> Underway {
        (self.frame_seconds, self.delta_time) = (Some(moment.seconds), moment.seconds);
        self.clock += f64::from(moment.seconds);
        self.shells_fly_for -= moment.seconds;
        let updated_levels: Vec<u64> = self.levels.keys().copied().collect();
        let of_devices = self.devices.values_mut().map(|device| &mut device.level);
        self.levels.values_mut().chain(of_devices).for_each(|level| level.move_the_clock_on(moment.seconds));
        self.prepare_the_levels();
        let (acts, made_before, volleys_before) = (self.lets_them_act(), self.devices_made, self.volleys_fired);
        self.is_updating = true;
        let underway =
            Underway { moment, pause_time: self.pause_time, acts, made_before, volleys_before, updated_levels };
        self.pass_the_levels(stage, underway.frame(), |id| id == START);
        underway
    }

    pub fn update_up_to_the_controller(&mut self, stage: &mut Stage, index: usize, underway: &Underway) {
        if self.fighters[index].is_here() {
            self.fighters[index].update_up_to_the_controller(&self.anatomy, stage, underway.frame(), underway.acts);
        }
    }

    pub fn update_from_the_controller_on(&mut self, stage: &mut Stage, index: usize, underway: &Underway) {
        let statics = self.statics(stage.side);
        let Underway { moment, acts, .. } = *underway;
        if self.fighters[index].is_here() {
            self.fighters[index].update_from_the_controller_on(&self.anatomy, stage, moment, acts, &statics);
            self.hear_the_shakes_of_the_fighters();
            self.make_what_was_shot(stage, index);
        }
    }

    pub fn finish_the_update(&mut self, stage: &mut Stage, underway: Underway) {
        let frame = underway.frame();
        let Underway { moment, made_before, volleys_before, updated_levels, .. } = underway;
        self.pass_the_levels(stage, frame, |id| id != START && updated_levels.contains(&id));
        self.pass_the_killing_floors(stage);
        self.update_weapons_and_devices(stage, frame, made_before);
        self.let_vanish(stage);
        self.pass_the_loose(stage, moment.seconds);
        self.lay_down_what_was_tossed(stage);
        self.pass_the_shots(stage, moment.seconds, volleys_before);
        self.go_on_with_the_devices(stage, made_before);
        self.pass_the_glue(stage);
        self.start_the_shots(stage, volleys_before);
        self.is_updating = false;
        self.begin_what_was_made(stage);
        self.note_the_weapons();
        self.follow_the_ball(&stage.scene);
        let realtime_seconds = self.realtime_seconds.take().unwrap_or(moment.real_seconds);
        let seconds = moment.seconds;
        self.unfinished = Some(Unfinished { seconds, realtime_seconds, made_before, updated_levels });
        self.frame_seconds = None;
    }

    pub(crate) fn make_what_was_shot(&mut self, stage: &mut Stage, shooter: usize) {
        for fired in std::mem::take(&mut self.fighters[shooter].fired) {
            self.fire_what_was_shot(stage, shooter, fired);
        }
        self.lay_down_what_was_emptied(stage, shooter);
    }

    fn fire_what_was_shot(&mut self, stage: &mut Stage, shooter: usize, fired: Fired) {
        let sync_index = fired.sync_index;
        let made = self.fire_from(stage, shooter, fired);
        let snake = made.filter(|device| self.devices.get(device).is_some_and(|device| device.snake.is_some()));
        self.snake_shots.extend(snake.map(|device| SnakeShot { shooter, device, sync_index }));
    }

    /// Unity goes on with coroutines once the `Update` of everything is over, first with those that wait only for a frame.
    pub fn go_on_grabbing(&mut self, stage: &mut Stage, began: Range<u64>) {
        let Some(Unfinished { seconds, .. }) = self.unfinished else { return };
        for fighter in present(&mut self.fighters) {
            Fighting::go_on_grabbing(fighter, &self.anatomy, stage, seconds, &began);
        }
    }

    pub fn resume_coroutines(&mut self, stage: &mut Stage) {
        let Some(Unfinished { seconds, realtime_seconds, .. }) = self.unfinished else { return };
        self.frame_seconds = Some(seconds);
        for fighter in present(&mut self.fighters) {
            fighter.resume_coroutines(&self.anatomy, stage, realtime_seconds);
        }
        for (index, fired) in self.shots_just_fired() {
            self.fire_what_was_shot(stage, index, fired);
        }
        self.note_the_weapons();
        self.frame_seconds = None;
    }

    fn shots_just_fired(&mut self) -> Vec<(usize, Fired)> {
        let fired = |(index, fighter): (usize, &mut Fighter)| {
            std::mem::take(&mut fighter.fired).into_iter().map(move |fired| (index, fired))
        };
        self.fighters.iter_mut().enumerate().flat_map(fired).collect()
    }

    pub(crate) fn note_what_is_picked_up(&mut self, weapon: usize) {
        const LIGHTSABER: usize = 15;
        if weapon == LIGHTSABER {
            self.steam_stats.unlock_achievement(EAchievement::Lightsaber);
        }
    }

    pub fn hand_over(&mut self, stage: &mut Stage, player: usize, weapon: usize) {
        self.note_what_is_picked_up(weapon);
        let fighter = &mut self.fighters[player];
        Fighting::pick_up_weapon(fighter, &self.anatomy, stage, weapon, self.delta_time);
        self.lay_down_what_was_tossed(stage);
        self.note_the_weapons();
    }

    pub(crate) fn statics(&self, side: Side) -> Statics {
        Statics {
            time_scale: self.time_scale,
            time: self.clock as f32,
            is_paused: self.is_paused,
            is_typing: self.is_typing,
            is_network_match: side.is_online(),
            is_play_testing: self.is_play_testing,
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

    /// The engine passes on touch by touch, each to both objects, and an object to its scripts in their order: the ground
    /// check comes last, as `CharacterInformation` adds it to the limbs only when it starts.
    fn collide(&mut self, stage: &mut Stage, before: &[Vec3]) {
        for heard in self.what_is_heard_of(stage.scene.touches(), stage, before) {
            match heard {
                Heard::Thing { thing, other, rush } => {
                    WeaponPickUp::on_collision_enter(self, stage, thing, other, rush);
                }
                Heard::Device(bump) => self.bump(stage, bump),
                Heard::Part { of, node, touch } => self.let_a_part_feel(stage, of, node, &touch),
                Heard::Fighter { touch, ground, is_new } => {
                    if is_new {
                        if let Some(thing) = touch.other.filter(|thing| self.is_a_weapon_to_pick_up(*thing)) {
                            BodyPart::on_collision_enter(self, stage, touch.own.0, thing);
                        }
                        PunchForce::on_collision_enter(self, stage, &touch);
                    } else if let Some(other) = touch.other {
                        BodyPart::on_collision_stay(self, stage, touch.own_body, other);
                    }
                    if let Some(ground) = ground {
                        CheckForGroundCollision::collide(self, stage, touch.own.0, &ground);
                    }
                }
            }
            self.hear_the_shakes_of_the_fighters();
        }
    }

    fn let_a_part_feel(&mut self, stage: &mut Stage, of: Thing, node: usize, touch: &Touch) {
        match of {
            Thing::Level(id) => {
                self.levels.get_mut(&id).into_iter().for_each(|level| level.feel(stage, node, touch));
                self.hear_the_shakes_of_the_levels();
            }
            Thing::Device(id) => {
                self.devices.get_mut(&id).into_iter().for_each(|device| device.level.feel(stage, node, touch));
                self.hear_the_device(stage, id);
            }
            Thing::Loose(_) => {}
        }
    }

    fn who_hears_of_touches(&self, stage: &Stage) -> BTreeMap<ShapeId, (Thing, usize)> {
        let levels = self.levels.iter().map(|(id, level)| (Thing::Level(*id), level));
        let devices = self.devices.iter().map(|(id, device)| (Thing::Device(*id), &device.level));
        let all = levels.chain(devices);
        all.flat_map(|(of, level)| {
            level.shapes_that_hear_of_touches(stage).map(move |(shape, node)| (shape, (of, node)))
        })
        .collect()
    }

    fn what_is_heard_of(&mut self, touches: &[Touched], stage: &Stage, before: &[Vec3]) -> Vec<Heard> {
        let scene = &stage.scene;
        if touches.is_empty() {
            return vec![];
        }
        let hearing = self.who_hears_of_touches(stage);
        let mut heard = Vec::new();
        for touched @ Touched { shapes: (first, second), contacts, is_new } in touches {
            let sides = Touch::both_sides(touched, scene, before);
            let shapes = [*first, *second];
            let normal = contacts[0].normal;
            let contact = &contacts[0];
            let bodies = shapes.map(|shape| scene.shapes[shape].body);
            let speed = |body: Option<BodyId>| body.map_or(Vec3::ZERO, |body| before[body]);
            let rush = speed(bodies[0]) - speed(bodies[1]);
            let relative_velocity = length(rush);
            for ((shape, touch), (own, other, normal, rush)) in
                sides.into_iter().zip([(0, 1, normal, rush), (1, 0, -normal, -rush)])
            {
                heard.extend(hearing.get(&shape).map(|(of, node)| Heard::Part { of: *of, node: *node, touch }));
                let Some(own_body) = bodies[own] else { continue };
                if *is_new {
                    if self.loose.contains_key(&own_body) {
                        heard.push(Heard::Thing { thing: own_body, other: bodies[other], rush });
                    }
                    if let Some(device) = self.device_bodies.get(&own_body).copied() {
                        heard.push(Heard::Device(Bump { device, body: own_body, other: bodies[other] }));
                    }
                }
                let Some(own) = self.owners.get(&own_body).copied() else { continue };
                let owner_of_other = bodies[other].and_then(|body| self.owners.get(&body));
                if owner_of_other.is_some_and(|(fighter, _)| *fighter == own.0) {
                    continue;
                }
                let is_owned = owner_of_other.is_some();
                let shape = shapes[other];
                let layer = scene.layer_of_the_object_hit(shape);
                let touch = punch_force::Collision {
                    own,
                    own_body,
                    other: bodies[other],
                    other_layer: layer,
                    relative_velocity,
                    at: contact.point,
                };
                let (index, Piece::Limb(limb)) = own else {
                    heard.push(Heard::Fighter { touch, ground: None, is_new: *is_new });
                    continue;
                };
                let wearer = self.wearer_of(shape);
                let hazard = self.hazards.get(&shape).copied().or_else(|| wearer?.1.hazard());
                let belongs_to_a_player = is_owned || wearer.is_some();
                let belongs_to_a_controller =
                    belongs_to_a_player || bodies[other].is_some_and(|body| self.snake_with(body).is_some());
                if *is_new && limb.is_a_knee() && FootDust::on_collision_enter(normal, belongs_to_a_controller) {
                    self.fighters[index].events.push(Event::Stamped(contact.point));
                }
                let ground = Collision { limb, hazard, belongs_to_a_controller, layer, normal, point: contact.point };
                heard.push(Heard::Fighter { touch, ground: Some(ground), is_new: *is_new });
            }
        }
        heard
    }

    pub(crate) fn push_all(&mut self, stage: &mut Stage, by: usize, pushes: Vec<(usize, Piece, Vec3)>) {
        if self.fighters[by].controller.has_control {
            for (fighter, piece, force) in pushes {
                self.push(stage, by, (fighter, piece), force);
            }
        }
    }

    /// A weapon in a hand has no index that a message could name, so online the game leaves the push on it out.
    pub(crate) fn push(&mut self, stage: &mut Stage, by: usize, (fighter, piece): (usize, Piece), force: Vec3) {
        let (scene, side) = (&mut stage.scene, stage.side);
        match piece {
            Piece::Limb(limb) => {
                knock(scene, self.fighters[fighter].body(limb), force);
                let (kind, delays_syncing) = (PushKind::Impulse, fighter != by);
                self.fighters[by].events.push(Event::Pushed { fighter, limb, force, kind, delays_syncing });
            }
            Piece::Weapon => {
                if let Some(held) = self.fighters[fighter].held.as_ref().filter(|_| !side.is_online()) {
                    knock(scene, held.body(), force);
                }
            }
        }
    }
}

enum Heard {
    Thing { thing: BodyId, other: Option<BodyId>, rush: Vec3 },
    Device(Bump),
    Part { of: Thing, node: usize, touch: Touch },
    Fighter { touch: punch_force::Collision, ground: Option<Collision>, is_new: bool },
}

fn present(fighters: &mut [Fighter]) -> impl Iterator<Item = &mut Fighter> {
    fighters.iter_mut().filter(|fighter| fighter.is_here())
}

pub(crate) fn knock(scene: &mut Scene, body: BodyId, impulse: Vec3) {
    scene.bodies[body].shove(impulse, Push::Impulse);
}

#[cfg(test)]
mod tests {
    use sf_maps::{Node, Part, PhysicsSettings, ShakeOnImpact};
    use sf_physics::math::{Quat, vec3};
    use sf_physics::{Contact, Touched};

    use super::*;
    use crate::Toss;
    use crate::puppet::{GUN, SWORD, ground, puppet};

    fn who_hears_of(brawl: &mut Brawl, stage: &Stage, shapes: (ShapeId, ShapeId)) -> Vec<Option<BodyId>> {
        let contacts = vec![Contact { point: Vec3::ZERO, normal: vec3(0.0, 1.0, 0.0), separation: 0.0 }];
        let touched = Touched { shapes, contacts, is_new: true };
        let heard = brawl.what_is_heard_of(&[touched], stage, &vec![Vec3::ZERO; stage.scene.bodies.len()]);
        let who = heard.iter().filter_map(|heard| match heard {
            Heard::Thing { thing, .. } => Some(Some(*thing)),
            Heard::Part { .. } => Some(None),
            _ => None,
        });
        who.collect()
    }

    #[test]
    fn what_shrinks_is_updated_before_a_weapon_that_is_taken_afterward() {
        let (mut stage, mut brawl) = (Stage::new(&PhysicsSettings::default()), Brawl::new(puppet()));
        brawl.join(&mut stage, vec3(0.0, 5.0, 0.0));
        let gun = brawl.lay(&mut stage, GUN, vec3(0.0, 9.0, 0.0), Quat::IDENTITY, Toss::Falls).expect("a gun");
        brawl.shrink_what_goes_with_the_level(&mut stage);
        brawl.hand_over(&mut stage, 0, SWORD);
        assert_eq!(brawl.order_of_updates(0), [Whose::Lying(gun), Whose::AllThatShrinks, Whose::Held(0)]);
    }

    fn with_a_floor_that_shakes(brawl: &mut Brawl, stage: &mut Stage) -> ShapeId {
        let mut floor = ground([0.0; 3], [1.0; 3]);
        floor.nodes[0].parts.push(Part::ShakeOnImpact(ShakeOnImpact {
            ignore_rigidbodies: false,
            amount: 1.0,
            threshold: 1.0,
            scale_with_impact: false,
            impact_clips: 0,
        }));
        let level = Level::new(stage, &floor, Luck::of(|_, [least, _]| least));
        let floor = level.shapes_that_hear_of_touches(stage).next().expect("a floor that shakes").0;
        brawl.levels.insert(START, level);
        floor
    }

    #[test]
    fn a_floor_that_is_hit_shakes_the_camera_before_the_next_touch_is_heard() {
        let (mut stage, mut brawl) = (Stage::new(&PhysicsSettings::default()), Brawl::new(puppet()));
        let floor = with_a_floor_that_shakes(&mut brawl, &mut stage);
        brawl.levels.get_mut(&START).expect("the floor").update(&mut stage, Frame::of(1.0));
        let gun = brawl.lay(&mut stage, GUN, vec3(0.0, 5.0, 0.0), Quat::IDENTITY, Toss::Falls).expect("a gun");
        let solid = stage.scene.shapes_of(gun)[0];
        let contacts = vec![Contact { point: Vec3::ZERO, normal: vec3(0.0, 1.0, 0.0), separation: 0.0 }];
        let touched = Touched { shapes: (solid, floor), contacts, is_new: true };
        let falling = vec![vec3(0.0, -9.0, 0.0); stage.scene.bodies.len()];
        let [_, (_, touch)] = Touch::both_sides(&touched, &stage.scene, &falling);
        brawl.let_a_part_feel(&mut stage, Thing::Level(START), 0, &touch);
        assert_eq!(brawl.shakes.len(), 1);
    }

    #[test]
    fn two_that_hit_each_other_hear_of_it_in_the_order_of_the_engine() {
        let mut stage = Stage::new(&PhysicsSettings::default());
        let mut brawl = Brawl::new(puppet());
        let floor = with_a_floor_that_shakes(&mut brawl, &mut stage);
        let mut lay =
            |along: f32| brawl.lay(&mut stage, GUN, vec3(0.0, 5.0, along), Quat::IDENTITY, Toss::Falls).expect("a gun");
        let guns = [lay(0.0), lay(3.0)];
        let shape_of = |body: BodyId| {
            let mut shapes = stage.scene.shapes.iter();
            shapes.position(|shape| shape.body == Some(body)).expect("a solid gun")
        };
        let [first, second] = guns.map(|gun| (shape_of(gun), Some(gun)));
        let floor = (floor, None);
        for (one, other) in [(first, second), (second, first), (first, floor), (floor, first)] {
            assert_eq!(who_hears_of(&mut brawl, &stage, (one.0, other.0)), [one.1, other.1]);
        }
    }

    fn with_a_gun() -> (Brawl, Stage) {
        let mut stage = Stage::new(&PhysicsSettings::default());
        let mut brawl = Brawl::new(puppet());
        brawl.join(&mut stage, vec3(0.0, 1.0, 0.0));
        brawl.hand_over(&mut stage, 0, GUN);
        (brawl, stage)
    }

    #[test]
    fn a_gun_that_is_dropped_for_another_one_updates_before_it() {
        let (mut brawl, mut stage) = with_a_gun();
        brawl.hand_over(&mut stage, 0, SWORD);
        brawl.lay_down_what_was_tossed(&mut stage);
        let lying = brawl.loose.values().next().expect("the gun").turn;
        assert!(lying < brawl.fighters[0].held.as_ref().expect("the sword").turn);
    }

    #[test]
    fn a_hand_reaches_for_its_weapon_when_its_turn_among_the_coroutines_comes() {
        const UP: Vec3 = vec3(0.0, 50.0, 0.0);
        let (mut brawl, mut stage) = with_a_gun();
        brawl.fighters[0].fighting.grabs.clear();
        let out_of_reach = Transform { position: -UP, rotation: Quat::IDENTITY };
        stage.scene.place(brawl.fighters[0].body(Limb::RightHand), &out_of_reach);
        let began = stage.next_in_the_order_of_updates();
        brawl.hand_over(&mut stage, 0, SWORD);
        let sword = brawl.fighters[0].held.as_ref().expect("the sword").body();
        let moment = Moment { seconds: 1.0 / 60.0, real_seconds: 1.0 / 60.0 };
        brawl.every_frame(&mut stage, moment);
        brawl.update(&mut stage, moment);
        brawl.fighters[0].aim.carry_to(UP);
        let mut height_after = |turns: Range<u64>| {
            brawl.go_on_grabbing(&mut stage, turns);
            stage.scene.bodies[sword].pose().position.y
        };
        assert!(height_after(0..began) < 10.0);
        assert!(height_after(began..u64::MAX) > 40.0);
    }

    #[test]
    fn where_the_hand_was_is_known_only_in_the_frame_in_which_it_goes_to_its_weapon() {
        let (mut brawl, mut stage) = with_a_gun();
        brawl.fighters[0].fighting.grabs.clear();
        let hand = brawl.fighters[0].body(Limb::RightHand);
        let out_of_reach = Transform { position: vec3(0.0, 0.0, 50.0), rotation: Quat::IDENTITY };
        stage.scene.place(hand, &out_of_reach);
        brawl.hand_over(&mut stage, 0, SWORD);
        let moment = Moment { seconds: 1.0 / 60.0, real_seconds: 1.0 / 60.0 };
        brawl.every_frame(&mut stage, moment);
        assert!(brawl.fighters[0].hand_before_the_grab.is_none(), "the hand still reaches");
        let sword = brawl.fighters[0].held.as_ref().expect("the sword").body();
        let mut beside = stage.scene.bodies[sword].pose();
        beside.position.z += 0.25;
        stage.scene.place(hand, &beside);
        brawl.every_frame(&mut stage, moment);
        assert_eq!(brawl.fighters[0].hand_before_the_grab.map(|before| before.position), Some(beside.position));
        assert_ne!(stage.scene.place_of_the_object(hand).position, beside.position);
        brawl.every_frame(&mut stage, moment);
        assert!(brawl.fighters[0].hand_before_the_grab.is_none());
    }

    #[test]
    fn a_gun_that_is_held_still_stays_where_slow_motion_showed_it_last() {
        let (mut brawl, mut stage) = with_a_gun();
        let anatomy = brawl.anatomy.clone();
        let gun = brawl.fighters[0].held.as_ref().expect("the gun").body();
        stage.scene.bodies[gun].velocity = vec3(0.0, 0.0, 3.0);
        stage.scene.smooth_every_object();
        brawl.step(&mut stage);
        brawl.step(&mut stage);
        brawl.show_objects_between_steps(&mut stage, 0.5);
        let shown = |brawl: &Brawl| brawl.fighters[0].weapon_object(&anatomy).expect("the gun").place().position;
        let before = shown(&brawl);
        brawl.fighters[0].hold(&anatomy, &mut stage, true);
        stage.scene.stop_smoothing();
        brawl.step(&mut stage);
        assert_eq!(shown(&brawl), before);
        assert_ne!(stage.scene.bodies[gun].pose().position, before);
    }

    #[test]
    fn a_part_that_goes_with_the_level_shrinks_only_while_it_is_out_and_never_comes_back() {
        const HALF_A_SECOND: Moment = Moment { seconds: 0.5, real_seconds: 0.5 };
        let mut anatomy = puppet();
        let gun = &mut Arc::make_mut(&mut anatomy.armory)[GUN];
        let body = gun.tree.nodes[gun.node].parts.iter().find(|part| matches!(part, Part::Body(_))).cloned();
        let parts = body.into_iter().chain([Part::RemovedOnLevelChange]).collect();
        gun.tree.nodes.push(Node { parent: Some(gun.node as u32), parts, ..gun.tree.nodes[gun.node].clone() });
        let (mut stage, mut brawl) = (Stage::new(&PhysicsSettings::default()), Brawl::new(anatomy));
        brawl.join(&mut stage, vec3(0.0, 1.0, 0.0));
        brawl.hand_over(&mut stage, 0, GUN);
        brawl.shrink_what_goes_with_the_level(&mut stage);
        let mut bodies_after = |weapons: &[usize]| {
            for weapon in weapons {
                brawl.hand_over(&mut stage, 0, *weapon);
            }
            brawl.every_frame(&mut stage, HALF_A_SECOND);
            brawl.fighters[0].held.as_ref().expect("a weapon").bodies.len()
        };
        assert_eq!(bodies_after(&[]), 2);
        assert_eq!([bodies_after(&[SWORD]), bodies_after(&[]), bodies_after(&[])], [1; 3]);
        assert_eq!([bodies_after(&[GUN]), bodies_after(&[])], [2, 1]);
        assert_eq!(bodies_after(&[SWORD, GUN]), 1);
    }
}

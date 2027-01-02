use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

use sf_maps::{Call, CallAction, EffectId, Hazard, Node, Part, Tree, UnityRandom};
use sf_physics::math::{Quat, Transform, Vec3, vec3};
use sf_physics::unity::{Local, Object};
use sf_physics::{BodyId, Scene, ShapeId};

use crate::arrival::Cue;
use crate::moment::Moment;
use crate::people::People;
use crate::scripts::{
    RemoveAfterSeconds, RemoveOffScreen, Script, ShrinkOverTime, Touch, WeaponPickUp, act_on_an_object,
    execution_order, script_of,
};
use crate::{Added, Stage, is_active, is_under, local, object, vector};

pub trait Draw: Send {
    fn draw(&mut self, node: usize, between: [f32; 2]) -> f32;
    fn copy(&self) -> Luck;
}

impl<D: FnMut(usize, [f32; 2]) -> f32 + Clone + Send + 'static> Draw for D {
    fn draw(&mut self, node: usize, between: [f32; 2]) -> f32 {
        self(node, between)
    }

    fn copy(&self) -> Luck {
        Luck::of(self.clone())
    }
}

#[derive(Default)]
pub struct Luck(Option<Box<dyn Draw>>);

impl Luck {
    pub fn of(draw: impl FnMut(usize, [f32; 2]) -> f32 + Clone + Send + 'static) -> Self {
        Self(Some(Box::new(draw)))
    }

    pub(crate) fn is_told(&self) -> bool {
        self.0.is_some()
    }

    pub fn draw(&mut self, random: &mut UnityRandom, node: usize, between: [f32; 2]) -> f32 {
        match &mut self.0 {
            Some(told) => told.draw(node, between),
            None => random.between(between[0], between[1]),
        }
    }

    pub fn draw_whole(&mut self, random: &mut UnityRandom, node: usize, [low, high]: [i32; 2]) -> f32 {
        match &mut self.0 {
            Some(told) => told.draw(node, [low as f32, high as f32]).floor().min((high - 1) as f32),
            None => random.range(low, high) as f32,
        }
    }
}

impl std::fmt::Debug for Luck {
    fn fmt(&self, to: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        to.write_str("Luck")
    }
}

impl Clone for Luck {
    fn clone(&self) -> Self {
        self.0.as_ref().map(|told| told.copy()).unwrap_or_default()
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub seconds: f32,
    pub unscaled_seconds: f32,
    pub pause_time: f32,
}

impl Frame {
    pub fn of(seconds: f32) -> Self {
        Self { seconds, unscaled_seconds: seconds, pause_time: 1.0 }
    }
}

#[derive(Clone, Debug)]
pub enum Happening {
    Spawn { spawnable: u16, place: Transform, degrees: Vec3, is_shared: bool, removed_off_screen: bool },
    Make { effect: EffectId, place: Transform, by: usize, hears_who_is_to_blame: bool },
    Break { node: usize, force: Vec3, multiplier: f32 },
    Gone { node: usize },
    Choose { node: usize, chosen: Vec<usize> },
    Shake(Vec3),
    Carry { body: BodyId, by: Vec3 },
    Called { node: usize, action: CallAction },
    Heard(MapSound),
    PlayedParticles { node: usize },
    StoppedParticles { node: usize },
    Sprinkled { node: usize, turned: Option<Quat>, start_speed: f32, count: i32 },
    PlayedOneShot { node: usize, clip: usize, volume: f32, pitch: Option<f32> },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MapSound {
    GhostPlatform,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum State {
    Ghost { is_on: bool },
    Path { target: usize },
    Pillar { value: f32 },
    Animation { seconds: f32 },
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Materials {
    #[default]
    Own,
    On,
    Off,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Look {
    pub materials: Materials,
    pub material: Option<usize>,
    pub texture_offset: Option<f32>,
    pub fades_to_volume: Option<f32>,
    pub sprite: Option<usize>,
}

/// The engine runs the scripts of a scene that it loads in the order of the file. What is copied or switched on together
/// runs from the last one to the first, behind everything that runs already. A map is hidden once before it slides in, so
/// this is how its scripts run in the fight. It shows in the numbers of the contacts, the frame in which a ghost platform
/// starts to grow, and where the lava on a pillar ends.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Turn {
    execution_order: i32,
    joined: usize,
    in_its_batch: (i64, i64),
}

#[derive(Clone)]
pub struct Level {
    pub tree: Tree,
    pub added: Added,
    pub people: Arc<People>,
    pub is_fight_on: bool,
    pub is_in_the_menu: bool,
    pub plays_here: Vec<usize>,
    pub happened: Vec<Happening>,
    pub cues: Vec<Cue>,
    pub slides_to: Option<Vec3>,
    pub turn: u64,
    pub looks: BTreeMap<usize, Look>,
    pub(crate) has_just_slid: bool,
    pub(crate) copies: BTreeMap<usize, Level>,
    scripts: Vec<(usize, Option<Box<dyn Script>>)>,
    scripts_at: Vec<Vec<usize>>,
    orders: Vec<(i32, i64)>,
    turns: BTreeMap<Turn, usize>,
    shrinking: BTreeSet<usize>,
    scale_before_it_shrank: Option<Vec3>,
    updates_left: VecDeque<usize>,
    wait_for_the_end_of_the_frame: Vec<usize>,
    pub(crate) is_loading_a_scene: bool,
    joined: usize,
    pub(crate) has_been_on: Vec<bool>,
    pub drawn_when_awake: BTreeMap<(usize, usize), f32>,
    pub snake_draws_from: Option<UnityRandom>,
    pub(crate) distances_to_hit: BTreeMap<usize, f32>,
    places_before_the_late_update: Vec<(usize, Local)>,
    wobbles: BTreeMap<usize, f32>,
    triggers: Arc<[usize]>,
    leaving: Vec<usize>,
    falling_apart: Vec<usize>,
    destroyed: Vec<usize>,
    frame: Frame,
    has_begun_the_frame: bool,
    seconds_now: f32,
    pub(crate) luck: Luck,
}

fn triggers(tree: &Tree) -> Arc<[usize]> {
    let is_one = |part: &Part| {
        matches!(
            part,
            Part::BurnsInside { .. }
                | Part::TriggerDamageOnce { .. }
                | Part::ParticleTrigger { .. }
                | Part::WobbleTrigger { .. }
        )
    };
    (0..tree.nodes.len()).filter(|node| tree.nodes[*node].parts.iter().any(is_one)).collect()
}

impl std::fmt::Debug for Level {
    fn fmt(&self, out: &mut std::fmt::Formatter) -> std::fmt::Result {
        out.debug_struct("Level").field("name", &self.tree.name).finish_non_exhaustive()
    }
}

impl Level {
    pub fn new(stage: &mut Stage, tree: &Tree, luck: Luck) -> Self {
        let mut level = Self::load(stage, tree, luck);
        level.update(stage, Frame::of(0.0));
        level
    }

    pub fn new_with(stage: &mut Stage, tree: &Tree, beside: &Tree, luck: Luck) -> (Self, Vec<Option<BodyId>>) {
        let [beside, added] = stage.load_together([beside, tree]);
        (Self::of(tree, added, luck).started_as_a_scene(stage), beside.bodies)
    }

    /// The game loads a map before the steps of a frame and updates its scripts for the first time after them.
    pub fn load(stage: &mut Stage, tree: &Tree, luck: Luck) -> Self {
        Self::build(stage, tree, luck).started_as_a_scene(stage)
    }

    fn started_as_a_scene(mut self, stage: &mut Stage) -> Self {
        self.is_loading_a_scene = true;
        self.start(stage, Frame::of(0.0));
        self.is_loading_a_scene = false;
        self
    }

    pub(crate) fn copied(stage: &mut Stage, tree: &Tree, luck: Luck) -> Self {
        let mut level = Self::build(stage, tree, luck);
        level.start(stage, Frame::of(0.0));
        level
    }

    pub fn build_at(stage: &mut Stage, tree: &Tree, place: &Transform, luck: Luck) -> Self {
        Self::build(stage, &placed(tree, place), luck)
    }

    fn build(stage: &mut Stage, tree: &Tree, luck: Luck) -> Self {
        let level = Self::of(tree, stage.load(tree, None), luck);
        Self { turn: stage.next_in_the_order_of_updates(), ..level }
    }

    fn of(tree: &Tree, added: Added, luck: Luck) -> Self {
        let nodes = tree.nodes.len();
        Self {
            tree: tree.clone(),
            added,
            people: Arc::default(),
            is_fight_on: false,
            is_in_the_menu: false,
            plays_here: vec![],
            happened: vec![],
            cues: vec![],
            slides_to: None,
            turn: 0,
            looks: BTreeMap::new(),
            has_just_slid: false,
            copies: BTreeMap::new(),
            scripts: vec![],
            scripts_at: vec![vec![]; nodes],
            orders: vec![],
            turns: BTreeMap::new(),
            shrinking: BTreeSet::new(),
            scale_before_it_shrank: None,
            updates_left: VecDeque::new(),
            wait_for_the_end_of_the_frame: vec![],
            is_loading_a_scene: false,
            joined: 0,
            has_been_on: vec![false; nodes],
            drawn_when_awake: BTreeMap::new(),
            snake_draws_from: None,
            distances_to_hit: BTreeMap::new(),
            places_before_the_late_update: vec![],
            wobbles: BTreeMap::new(),
            triggers: triggers(tree),
            leaving: vec![],
            falling_apart: vec![],
            destroyed: vec![],
            frame: Frame::of(0.0),
            has_begun_the_frame: false,
            seconds_now: 0.0,
            luck,
        }
    }

    pub fn start(&mut self, stage: &mut Stage, frame: Frame) {
        self.frame = frame;
        for root in self.roots() {
            self.start_the_scripts(stage, root, frame.seconds);
        }
    }

    pub fn begin(&mut self, stage: &mut Stage, frame: Frame) {
        self.start(stage, frame);
        self.update(stage, Frame::of(0.0));
        self.frame = frame;
    }

    pub(crate) fn roots(&self) -> Vec<usize> {
        (0..self.tree.nodes.len()).filter(|node| self.tree.nodes[*node].parent.is_none()).collect()
    }

    /// The engine begins to move the particles before the scripts run their `LateUpdate`, so they come out where things
    /// were until then.
    pub fn places_before_the_late_update(&self) -> &[(usize, Local)] {
        &self.places_before_the_late_update
    }

    pub fn late_update(&mut self, stage: &mut Stage, seconds: f32) {
        for (node, before) in &mut self.places_before_the_late_update {
            *before = local(&self.tree.nodes[*node]);
        }
        self.run(stage, seconds, |script, moment| script.late_update(moment));
    }

    pub fn step(&mut self, stage: &mut Stage) {
        stage.push();
        self.before_the_step(stage);
        let velocities: Vec<Vec3> = stage.scene.bodies.iter().map(|body| body.velocity).collect();
        stage.scene.step();
        self.after_the_step(stage, &velocities);
    }

    pub fn before_the_step(&mut self, stage: &mut Stage) {
        self.seconds_now = stage.scene.settings.step_seconds;
        self.copies.values_mut().for_each(|copy| copy.slides_to = self.slides_to);
        self.copies.values_mut().for_each(|copy| copy.before_the_step(stage));
        self.slide(stage);
        self.run(stage, self.seconds_now, |script, moment| script.fixed_update(moment));
    }

    pub fn after_the_step(&mut self, stage: &mut Stage, velocities_before: &[Vec3]) {
        self.follow_the_bodies(stage);
        let hearing: BTreeMap<ShapeId, usize> = self.shapes_that_hear_of_touches(stage).collect();
        let touches = stage.scene.touches().iter();
        let sides: Vec<_> = touches.flat_map(|own| Touch::both_sides(own, &stage.scene, velocities_before)).collect();
        for (shape, touch) in sides {
            if let Some(node) = hearing.get(&shape) {
                self.feel(stage, *node, &touch);
            }
        }
    }

    pub fn states(&self) -> impl Iterator<Item = (usize, State)> {
        self.scripts.iter().filter_map(|(node, script)| Some((*node, script.as_ref()?.get_data()?)))
    }

    pub fn is_active(&self, node: usize) -> bool {
        is_active(&self.tree.nodes, node)
    }

    pub fn has_triggers(&self) -> bool {
        !self.triggers.is_empty()
    }

    pub fn active_triggers(&self) -> impl Iterator<Item = usize> {
        self.triggers.iter().copied().filter(|node| self.is_active(*node))
    }

    pub fn body_with(&self, node: usize) -> Option<(usize, BodyId)> {
        let mut above = std::iter::successors(Some(node), |node| Some(self.tree.nodes[*node].parent? as usize));
        above.find_map(|node| Some((node, self.added.bodies[node]?)))
    }

    pub fn object_of(&self, node: usize) -> Object {
        object(&self.tree.nodes, None, node)
    }

    pub fn distance_to_hit(&self, node: usize) -> Option<f32> {
        self.distances_to_hit.get(&node).copied()
    }

    pub fn place_of(&self, node: usize) -> Transform {
        self.object_of(node).place()
    }

    pub fn write(&mut self, stage: &mut Stage, node: usize, to: Transform) {
        let Transform { position, rotation } = to;
        let mut moment = self.moment(stage, node, 0.0);
        let to = Local { position, rotation, ..moment.local() };
        moment.write(to);
    }

    pub fn set_layer_of_the_colliders(&mut self, stage: &mut Stage, layer: u8) {
        for node in self.added.colliders.iter().map(|own| own.node).collect::<Vec<_>>() {
            self.moment(stage, node, 0.0).set_layer(layer);
        }
    }

    pub fn switch_colliders(&mut self, stage: &mut Stage, node: usize, on: bool) {
        self.moment(stage, node, 0.0).switch_colliders(on);
    }

    pub fn middle_of(&self, node: usize) -> Vec3 {
        object(&self.tree.nodes, None, node).middle_of_looks(middle_in(&self.tree.nodes[node]))
    }

    pub fn bodies(&self) -> impl Iterator<Item = BodyId> {
        self.added.bodies.iter().copied().flatten()
    }

    pub fn nodes_under(&self, top: usize) -> Vec<usize> {
        (top..self.tree.nodes.len()).filter(|node| is_under(&self.tree.nodes, *node, top)).collect()
    }

    pub fn which_pieces_are_held<'a>(&'a self, scene: &'a Scene) -> impl Iterator<Item = bool> + 'a {
        let is_a_piece = |node: &usize| {
            let parts = &self.tree.nodes[*node].parts;
            parts.iter().any(|part| matches!(part, Part::Destructible(_)))
                && self.is_active(*node)
                && !self.is_destroyed(*node)
        };
        let is_held = |node: usize| self.added.bodies[node].is_some_and(|body| scene.bodies[body].is_kinematic);
        (0..self.tree.nodes.len()).filter(is_a_piece).map(is_held)
    }

    pub fn is_destroyed(&self, node: usize) -> bool {
        self.destroyed.iter().any(|top| is_under(&self.tree.nodes, node, *top))
    }

    pub fn destroy(&mut self, node: usize) {
        self.leaving.push(node);
    }

    pub fn give_way(&mut self, stage: &mut Stage, node: usize) {
        let threshold = self.tree.nodes[node].parts.iter().find_map(|part| match part {
            Part::Destructible(piece) if piece.simple || piece.event => Some(piece.threshold),
            _ => None,
        });
        if let Some(threshold) = threshold {
            self.break_at(stage, node, vec3(0.0, threshold * 2.0 + 1.0, 0.0), 1.0);
        }
    }

    pub fn remove_off_screen(&mut self) {
        self.add_script(0, Box::new(RemoveOffScreen::default()));
    }

    pub fn go_with_the_level(&mut self) {
        self.tree.nodes[0].parts.push(Part::RemovedOnLevelChange);
    }

    fn shrink_from(&mut self, node: usize) {
        self.shrinking.insert(self.scripts.len());
        let scale = vector(self.tree.nodes[node].scale);
        self.add_script(node, Box::new(ShrinkOverTime::default().started_at(scale)));
    }

    pub fn scale_before_it_shrank(&self) -> Option<Vec3> {
        self.scale_before_it_shrank
    }

    pub fn is_shrinking(&self) -> bool {
        !self.shrinking.is_empty()
    }

    pub fn shrink_what_goes_with_the_level(&mut self) {
        let goes = self.in_the_order_of_the_file(|part| matches!(part, Part::RemovedOnLevelChange));
        for node in goes.into_iter().filter(|node| self.is_active(*node)).collect::<Vec<_>>() {
            self.shrink_from(node);
        }
    }

    /// Unity hands a script the objects it finds in the order of their numbers, and those of a map follow its file.
    pub(crate) fn in_the_order_of_the_file(&self, is_sought: impl Fn(&Part) -> bool) -> Vec<usize> {
        let place = |(node, own): (usize, &Node)| {
            let part = own.parts.iter().position(&is_sought)?;
            Some((own.file_orders.get(part).copied().unwrap_or_default(), node))
        };
        let mut found: Vec<(i64, usize)> = self.tree.nodes.iter().enumerate().filter_map(place).collect();
        found.sort_unstable();
        found.into_iter().map(|(_, node)| node).collect()
    }

    pub fn bodies_in_the_order_of_the_file(&self, is_sought: impl Fn(&Part) -> bool) -> impl Iterator<Item = BodyId> {
        self.in_the_order_of_the_file(is_sought).into_iter().filter_map(|node| self.added.bodies[node])
    }

    pub fn remove_after(&mut self, node: usize, seconds: f32) {
        self.add_script(node, Box::new(RemoveAfterSeconds { time: seconds }));
    }

    fn add_script(&mut self, node: usize, script: Box<dyn Script>) {
        self.joined += 1;
        let index = self.scripts.len();
        self.note_what_moves_late(node, &*script);
        self.orders.push((0, 0));
        self.join(index);
        self.scripts_at[node].push(index);
        self.scripts.push((node, Some(script)));
    }

    fn note_what_moves_late(&mut self, node: usize, script: &dyn Script) {
        if let Some(moved) = script.moves_late(node) {
            self.places_before_the_late_update.push((moved, local(&self.tree.nodes[moved])));
        }
    }

    fn join(&mut self, script: usize) {
        let (execution_order, file_order) = self.orders[script];
        let direction = if self.is_loading_a_scene { 1 } else { -1 };
        let in_its_batch = (direction * file_order, direction * script as i64);
        self.turns.insert(Turn { execution_order, joined: self.joined, in_its_batch }, script);
    }

    fn join_again(&mut self, node: usize) {
        let is_back = |_: &Turn, script: &mut usize| self.scripts_at[node].contains(script);
        for (_, script) in self.turns.extract_if(.., is_back).collect::<Vec<_>>() {
            self.join(script);
        }
    }

    pub fn shift(&mut self, stage: &mut Stage, node: usize, by: Vec3) {
        let mut moment = self.moment(stage, node, 0.0);
        moment.set_position(node, moment.position(node) + by);
    }

    pub fn luck(&mut self) -> &mut Luck {
        &mut self.luck
    }

    pub fn node_of(&self, body: BodyId) -> Option<usize> {
        self.added.bodies.iter().position(|own| *own == Some(body))
    }

    pub fn hazards(&self) -> impl Iterator<Item = (ShapeId, Hazard)> {
        self.added.colliders.iter().filter_map(|own| {
            let mut parts = self.tree.nodes[own.node].parts.iter();
            let hazard = parts.find_map(|part| match part {
                Part::Collider(collider) => collider.hazard,
                _ => None,
            });
            Some((own.solid?.0, hazard?))
        })
    }

    pub fn play_animation(&mut self, stage: &mut Stage, node: usize) {
        self.run_at(stage, node, self.seconds_now, |script, moment| script.called(CallAction::PlayAnimation, moment));
    }

    pub fn strike(&mut self, stage: &mut Stage, node: usize, force: Vec3, multiplier: f32) {
        self.run_at(stage, node, self.seconds_now, |script, moment| script.collide(moment, force, multiplier));
    }

    pub fn on_trigger_stay(&mut self, stage: &mut Stage, node: usize, body: BodyId) {
        let step_seconds = stage.scene.settings.step_seconds;
        self.run_at(stage, node, step_seconds, |script, moment| script.on_trigger_stay(moment, body));
    }

    pub fn break_at(&mut self, stage: &mut Stage, node: usize, force: Vec3, multiplier: f32) {
        self.run_at(stage, node, self.seconds_now, |script, moment| {
            script.network_force_destruction(moment, force, multiplier);
        });
    }

    pub(crate) fn scripts_on(&mut self, node: usize) -> impl Iterator<Item = &mut Box<dyn Script>> {
        let on_the_node = self.scripts.iter_mut().filter(move |(own, _)| *own == node);
        on_the_node.filter_map(|(_, script)| script.as_mut())
    }

    pub fn seconds_before_spawn(&self, node: usize) -> Option<f32> {
        let scripts = self.scripts_at[node].iter().filter_map(|script| self.scripts[*script].1.as_ref());
        scripts.into_iter().find_map(|script| script.seconds_before_spawn())
    }

    pub fn weapon_lying_at(&mut self, node: usize) -> Option<&mut WeaponPickUp> {
        self.scripts_on(node).find_map(|script| script.weapon_pick_up())
    }

    pub fn follow_the_bodies(&mut self, stage: &Stage) {
        for node in 0..self.tree.nodes.len() {
            let Some(body) = self.added.bodies[node].map(|body| &stage.scene.bodies[body]) else { continue };
            if body.is_kinematic || body.sleep.asleep {
                continue;
            }
            self.stand_at(node, &body.pose());
        }
    }

    pub(crate) fn stand_at(&mut self, node: usize, place: &Transform) {
        let own = &self.tree.nodes[node];
        let parent = own.parent.map(|parent| object(&self.tree.nodes, None, parent as usize));
        let there = parent.unwrap_or_else(Object::world).local(place, local(own).scale);
        let Quat { x, y, z, w } = there.rotation;
        let own = &mut self.tree.nodes[node];
        (own.position, own.rotation) = (there.position.to_array(), [x, y, z, w]);
    }

    pub fn update(&mut self, stage: &mut Stage, frame: Frame) {
        self.start_the_frame(stage, frame);
        self.go_on_shrinking(stage, frame.seconds);
        self.go_on_after_the_updates(stage);
        self.end_the_frame(stage);
    }

    /// The engine moves its clock on before anything of a frame runs, so what the host says before the scripts update
    /// waits from this frame on.
    pub fn begin_a_frame(&mut self, seconds: f32) {
        if std::mem::replace(&mut self.has_begun_the_frame, true) {
            return;
        }
        self.copies.values_mut().for_each(|copy| copy.begin_a_frame(seconds));
        self.scripts.iter_mut().filter_map(|(_, script)| script.as_mut()).for_each(|own| own.begin_a_frame(seconds));
    }

    /// All scripts share the engine's clock. What the script of another level starts before this one has its turn counts
    /// with the time of the frame already.
    pub fn move_the_clock_on(&mut self, seconds: f32) {
        self.seconds_now = seconds;
    }

    pub fn start_the_frame(&mut self, stage: &mut Stage, frame: Frame) {
        self.begin_the_updates(stage, frame);
        while self.go_on_with_the_updates(stage) {}
    }

    pub fn begin_the_updates(&mut self, stage: &mut Stage, frame: Frame) {
        let seconds = frame.seconds;
        (self.frame, self.seconds_now) = (frame, seconds);
        self.begin_a_frame(seconds);
        self.has_begun_the_frame = false;
        self.copies.values_mut().for_each(|copy| copy.start_the_frame(stage, frame));
        self.updates_left = self.in_turn(|script| !self.shrinking.contains(script)).into();
    }

    /// What a script makes awakes and draws its random numbers before the next script runs, so this stops after each one
    /// that makes something and tells whether there may be more.
    pub fn go_on_with_the_updates(&mut self, stage: &mut Stage) -> bool {
        let is_made = |what: &Happening| matches!(what, Happening::Spawn { .. } | Happening::Make { .. });
        while let Some(index) = self.updates_left.pop_front() {
            self.run_one(stage, index, self.frame.seconds, &|script, moment| script.update(moment));
            if self.happened.iter().any(is_made) {
                return true;
            }
        }
        false
    }

    pub fn go_on_shrinking(&mut self, stage: &mut Stage, seconds: f32) {
        self.scale_before_it_shrank = self.is_shrinking().then(|| vector(self.tree.nodes[0].scale));
        for index in self.in_turn(|script| self.shrinking.contains(script)) {
            self.run_one(stage, index, seconds, &|script, moment| script.update(moment));
        }
    }

    /// The engine first updates everyone, then goes on with the coroutines, moves what has clips and updates everyone late.
    pub fn go_on_after_the_updates(&mut self, stage: &mut Stage) {
        let seconds = self.frame.seconds;
        self.copies.values_mut().for_each(|copy| copy.go_on_after_the_updates(stage));
        self.run(stage, seconds, |script, moment| script.after_the_updates(moment));
        self.remove_what_leaves(stage);
        self.follow_the_cues(stage, seconds);
        self.run(stage, seconds, |script, moment| script.play_clips(moment));
        self.late_update(stage, seconds);
        self.remove_what_leaves(stage);
    }

    pub fn end_the_frame(&mut self, stage: &mut Stage) {
        self.copies.values_mut().for_each(|copy| copy.end_the_frame(stage));
        for index in std::mem::take(&mut self.wait_for_the_end_of_the_frame) {
            self.run_one(stage, index, self.frame.seconds, &|script, moment| script.end_of_frame(moment));
        }
    }

    pub fn is_leaving(&self) -> bool {
        !self.leaving.is_empty()
    }

    /// Unity destroys at the next of three moments: after a physics step, after all updates or after all late updates.
    pub fn remove_what_leaves(&mut self, stage: &mut Stage) {
        for top in std::mem::take(&mut self.falling_apart) {
            stage.take_apart(&mut self.tree, None, &mut self.added, top);
        }
        for top in std::mem::take(&mut self.leaving) {
            stage.set_active(&mut self.tree, None, &mut self.added, (top, false));
            for node in (0..self.tree.nodes.len()).filter(|node| is_under(&self.tree.nodes, *node, top)) {
                self.scripts_at[node].iter().for_each(|script| self.scripts[*script].1 = None);
                self.scripts_at[node].clear();
            }
            self.destroyed.push(top);
            self.happened.push(Happening::Gone { node: top });
        }
    }

    fn start_the_scripts(&mut self, stage: &mut Stage, under: usize, seconds: f32) {
        self.draw_for_those_who_awake(stage, under);
        let mut set_aside = self.set_the_draws_of_the_start_aside(stage, under);
        for node in under..self.tree.nodes.len() {
            if !is_under(&self.tree.nodes, node, under) || !is_active(&self.tree.nodes, node) {
                continue;
            }
            if std::mem::replace(&mut self.has_been_on[node], true) {
                self.join_again(node);
                self.run_at(stage, node, seconds, |script, moment| script.on_enable(moment));
                continue;
            }
            let is_awake_first = |part: &Part| matches!(part, Part::RandomSize { .. });
            let mut places: Vec<usize> = (0..self.tree.nodes[node].parts.len()).collect();
            places.sort_by_key(|place| !is_awake_first(&self.tree.nodes[node].parts[*place]));
            for place in places {
                let part = self.tree.nodes[node].parts[place].clone();
                let then = set_aside.remove(&(node, place));
                let now = then.map(|then| std::mem::replace(&mut stage.random, then));
                let mut moment = self.moment(stage, node, seconds);
                moment.place = place;
                let mut script = script_of(&part, &mut moment);
                if let Some(script) = &mut script {
                    script.on_enable(&mut moment);
                }
                let asked = moment.asked;
                if let Some(now) = now {
                    stage.random = now;
                }
                if let Some(script) = script {
                    let index = self.scripts.len();
                    let file_order = self.tree.nodes[node].file_orders.get(place).copied().unwrap_or_default();
                    self.orders.push((execution_order(&part), file_order));
                    self.join(index);
                    self.scripts_at[node].push(index);
                    self.note_what_moves_late(node, &*script);
                    self.scripts.push((node, Some(script)));
                    self.note_if_it_waits(index);
                }
                self.act(stage, seconds, asked);
            }
        }
    }

    pub fn shapes_that_hear_of_touches(&self, stage: &Stage) -> impl Iterator<Item = (ShapeId, usize)> {
        let nodes = self.nodes_of_shapes(stage).into_iter().enumerate();
        nodes.filter_map(|(shape, node)| Some((shape, node.filter(|node| !self.scripts_at[*node].is_empty())?)))
    }

    pub fn feel(&mut self, stage: &mut Stage, node: usize, touch: &Touch) {
        self.run_at(stage, node, stage.scene.settings.step_seconds, |script, moment| {
            if touch.is_new {
                script.on_collision_enter(moment, touch);
            } else {
                script.on_collision_stay(moment, touch);
            }
        });
    }

    fn nodes_of_shapes(&self, stage: &Stage) -> Vec<Option<usize>> {
        let mut holders = vec![None; stage.scene.bodies.len()];
        for (node, body) in self.added.bodies.iter().enumerate() {
            if let Some(body) = body {
                holders[*body] = Some(node);
            }
        }
        let mut nodes = vec![None; stage.scene.shapes.len()];
        for own in &self.added.colliders {
            if let Some((shape, ..)) = own.solid {
                nodes[shape] = stage.scene.shapes[shape].body.and_then(|body| holders[body]).or(Some(own.node));
            }
        }
        nodes
    }

    fn act(&mut self, stage: &mut Stage, seconds: f32, asked: Vec<Call>) {
        for Call { node, action } in asked {
            let node = node as usize;
            match action {
                CallAction::SetActive { on } => self.set_active(stage, node, on, seconds),
                CallAction::Destroy => self.leaving.push(node),
                action => {
                    for index in self.scripts_at[node].clone() {
                        self.run_even_if_off(stage, index, seconds, &|script, moment| script.called(action, moment));
                    }
                    act_on_an_object(action, &mut self.moment(stage, node, seconds));
                }
            }
        }
    }

    pub(crate) fn set_active(&mut self, stage: &mut Stage, node: usize, on: bool, seconds: f32) {
        if self.tree.nodes[node].active == on {
            return;
        }
        if on {
            stage.set_active(&mut self.tree, None, &mut self.added, (node, on));
            self.joined += 1;
            self.start_the_scripts(stage, node, seconds);
            return;
        }
        for below in node..self.tree.nodes.len() {
            if is_under(&self.tree.nodes, below, node) {
                self.run_at(stage, below, seconds, |script, moment| script.on_disable(moment));
            }
        }
        stage.set_active(&mut self.tree, None, &mut self.added, (node, on));
    }

    fn moment<'a>(&'a mut self, stage: &'a mut Stage, node: usize, seconds: f32) -> Moment<'a> {
        Moment {
            stage,
            tree: &mut self.tree,
            added: &mut self.added,
            people: &self.people,
            is_fight_on: self.is_fight_on,
            is_in_the_menu: self.is_in_the_menu,
            plays_here: &self.plays_here,
            happened: &mut self.happened,
            falling_apart: &mut self.falling_apart,
            node,
            seconds,
            whole_frame: self.frame,
            asked: vec![],
            state1: None,
            joining: vec![],
            distances_to_hit: &mut self.distances_to_hit,
            wobbles: &mut self.wobbles,
            looks: &mut self.looks,
            drawn_when_awake: &self.drawn_when_awake,
            place: 0,
            luck: &mut self.luck,
        }
    }

    fn run(&mut self, stage: &mut Stage, seconds: f32, act: impl Fn(&mut dyn Script, &mut Moment)) {
        for index in self.in_turn(|_| true) {
            self.run_one(stage, index, seconds, &act);
        }
    }

    fn in_turn(&self, is_next: impl Fn(&usize) -> bool) -> Vec<usize> {
        self.turns.values().copied().filter(is_next).collect()
    }

    /// The engine goes on with what waits for the end of a frame in the order in which it began to wait.
    fn note_if_it_waits(&mut self, index: usize) {
        let waits = self.scripts[index].1.as_ref().is_some_and(|script| script.waits_for_the_end_of_the_frame());
        if !waits {
            self.wait_for_the_end_of_the_frame.retain(|waiting| *waiting != index);
        } else if !self.wait_for_the_end_of_the_frame.contains(&index) {
            self.wait_for_the_end_of_the_frame.push(index);
        }
    }

    pub(crate) fn run_at(
        &mut self,
        stage: &mut Stage,
        node: usize,
        seconds: f32,
        act: impl Fn(&mut dyn Script, &mut Moment),
    ) {
        for index in self.scripts_at[node].clone() {
            self.run_one(stage, index, seconds, &act);
        }
    }

    fn run_one(&mut self, stage: &mut Stage, index: usize, seconds: f32, act: &impl Fn(&mut dyn Script, &mut Moment)) {
        if is_active(&self.tree.nodes, self.scripts[index].0) {
            self.run_even_if_off(stage, index, seconds, act);
        }
    }

    fn run_even_if_off(
        &mut self,
        stage: &mut Stage,
        index: usize,
        seconds: f32,
        act: &impl Fn(&mut dyn Script, &mut Moment),
    ) {
        let node = self.scripts[index].0;
        let Some(mut script) = self.scripts[index].1.take() else { return };
        let mut moment = self.moment(stage, node, seconds);
        act(&mut *script, &mut moment);
        let (asked, state1, joining) = (moment.asked, moment.state1, moment.joining);
        self.scripts[index].1 = Some(script);
        self.note_if_it_waits(index);
        if let Some(on) = state1 {
            for index in &self.scripts_at[node] {
                self.scripts[*index].1.iter_mut().for_each(|script| script.set_state1(on));
            }
        }
        for (node, script) in joining {
            self.add_script(node, script);
        }
        self.act(stage, seconds, asked);
    }

    pub fn set_counters_under(&mut self, stage: &mut Stage, top: usize, seconds: f32) {
        for node in self.nodes_under(top) {
            self.run_at(stage, node, 0.0, |script, _| script.set_counter(seconds));
        }
    }

    pub fn act_at(&mut self, stage: &mut Stage, node: usize, seconds: f32, act: impl FnOnce(&mut Moment)) {
        let mut moment = self.moment(stage, node, seconds);
        act(&mut moment);
        let (asked, joining) = (moment.asked, moment.joining);
        for (node, script) in joining {
            self.add_script(node, script);
        }
        self.act(stage, seconds, asked);
    }
}

fn placed(tree: &Tree, place: &Transform) -> Tree {
    let mut tree = tree.clone();
    if let Some(root) = tree.nodes.first_mut() {
        let Quat { x, y, z, w } = place.rotation;
        (root.position, root.rotation) = (place.position.to_array(), [x, y, z, w]);
    }
    tree
}

pub(crate) fn middle_in(own: &Node) -> Vec3 {
    let middle = own.parts.iter().find_map(|part| match part {
        Part::Destructible(piece) => Some(vector(piece.middle)),
        _ => None,
    });
    middle.unwrap_or(Vec3::ZERO)
}

#[cfg(test)]
mod tests {
    use sf_maps::{Node, Part, PhysicsSettings, Tree};

    use super::{Frame, Level, Luck};
    use crate::Stage;

    fn node(file_order: i64) -> Node {
        Node {
            name: "Gun".into(),
            parent: None,
            active: true,
            layer: 0,
            position: [0.0; 3],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
            parts: vec![Part::Shrinks { seconds: 1.0 }, Part::RemovedOnLevelChange],
            file_orders: vec![file_order, file_order + 1],
        }
    }

    fn nodes_in_turn(level: &Level) -> Vec<usize> {
        level.turns.values().map(|script| level.scripts[*script].0).collect()
    }

    #[test]
    fn what_joins_later_runs_behind_the_scripts_of_the_file() {
        let mut stage = Stage::new(&PhysicsSettings::default());
        let tree = Tree { name: "Map".into(), nodes: [90, 50, 70].map(node).into() };
        let mut level = Level::load(&mut stage, &tree, Luck::of(|_, [low, _]| low));
        assert_eq!(nodes_in_turn(&level), [1, 2, 0], "a scene runs from its first script to its last");
        level.start(&mut stage, Frame::of(0.0));
        assert_eq!(nodes_in_turn(&level), [0, 2, 1], "what is switched on runs the other way round");

        level.shrink_what_goes_with_the_level();
        assert_eq!(nodes_in_turn(&level), [0, 2, 1, 1, 2, 0]);

        for is_on in [false, true] {
            level.set_active(&mut stage, 2, is_on, 0.0);
        }
        assert_eq!(nodes_in_turn(&level), [0, 1, 1, 0, 2, 2]);
    }
}

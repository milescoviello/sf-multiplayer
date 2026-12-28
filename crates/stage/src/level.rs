use std::collections::{BTreeMap, HashMap};

use sf_maps::{Call, CallAction, EffectId, Node, NodeId, Part, Tree};
use sf_physics::math::{Quat, Transform, Vec3};
use sf_physics::unity::{Local, Object};
use sf_physics::{BodyId, ShapeId, Touched};

use crate::scripts::{Script, Touch, act_on_an_object, script_of};
use crate::{Added, Stage, is_active, is_under, local, object};

pub type Luck = Box<dyn FnMut(usize, [f32; 2]) -> f32 + Send>;

#[derive(Clone, Copy, Debug)]
pub struct Frame {
    pub seconds: f32,
    pub unscaled_seconds: f32,
}

impl Frame {
    pub fn of(seconds: f32) -> Self {
        Self { seconds, unscaled_seconds: seconds }
    }
}

#[derive(Clone, Debug)]
pub enum Happening {
    Spawn { spawnable: u16, place: Transform, is_shared: bool },
    Make { effect: EffectId, place: Transform, by: usize },
    Break { node: usize, force: Vec3, multiplier: f32 },
    Gone { node: usize },
}

pub struct Level {
    pub tree: Tree,
    pub added: Added,
    pub people: BTreeMap<BodyId, usize>,
    pub is_fight_on: bool,
    pub is_online: bool,
    pub happened: Vec<Happening>,
    place: Option<Transform>,
    scripts: Vec<(usize, Option<Box<dyn Script>>)>,
    scripts_at: Vec<Vec<usize>>,
    has_been_on: Vec<bool>,
    ranks: Vec<usize>,
    stretches: BTreeMap<usize, f32>,
    leaving: Vec<usize>,
    unscaled_seconds: f32,
    luck: Luck,
}

pub struct Moment<'a> {
    pub stage: &'a mut Stage,
    pub tree: &'a mut Tree,
    pub added: &'a mut Added,
    pub people: &'a BTreeMap<BodyId, usize>,
    pub is_fight_on: bool,
    pub is_online: bool,
    pub happened: &'a mut Vec<Happening>,
    pub place: Option<Transform>,
    pub node: usize,
    pub seconds: f32,
    pub unscaled_seconds: f32,
    pub asked: Vec<Call>,
    ranks: &'a mut Vec<usize>,
    stretches: &'a mut BTreeMap<usize, f32>,
    luck: &'a mut Luck,
}

impl Level {
    pub fn new(stage: &mut Stage, tree: &Tree, place: Option<Transform>, luck: Luck) -> Self {
        let nodes = tree.nodes.len();
        let mut level = Self {
            tree: tree.clone(),
            added: stage.load(tree, place),
            people: BTreeMap::new(),
            is_fight_on: false,
            is_online: false,
            happened: vec![],
            place,
            scripts: vec![],
            scripts_at: vec![vec![]; nodes],
            has_been_on: vec![false; nodes],
            ranks: (0..nodes).collect(),
            stretches: BTreeMap::new(),
            leaving: vec![],
            unscaled_seconds: 0.0,
            luck,
        };
        for root in (0..nodes).filter(|node| tree.nodes[*node].parent.is_none()) {
            level.start_the_scripts(stage, root, 0.0);
        }
        level.update(stage, Frame::of(0.0));
        level
    }

    pub fn step(&mut self, stage: &mut Stage) {
        stage.push();
        self.before_the_step(stage);
        let velocities: Vec<Vec3> = stage.scene.bodies.iter().map(|body| body.velocity).collect();
        stage.scene.step();
        self.after_the_step(stage, &velocities);
    }

    pub fn before_the_step(&mut self, stage: &mut Stage) {
        self.run(stage, stage.scene.settings.step_seconds, |script, moment| script.before_the_step(moment));
    }

    pub fn after_the_step(&mut self, stage: &mut Stage, velocities_before: &[Vec3]) {
        self.follow_the_bodies(stage);
        self.tell_what_touched(stage, velocities_before);
    }

    pub fn strike(&mut self, stage: &mut Stage, node: usize, force: Vec3, multiplier: f32) {
        self.run_at(stage, node, 0.0, |script, moment| script.struck(moment, force, multiplier));
    }

    pub fn break_at(&mut self, stage: &mut Stage, node: usize, force: Vec3, multiplier: f32) {
        self.run_at(stage, node, 0.0, |script, moment| script.broken(moment, force, multiplier));
    }

    fn follow_the_bodies(&mut self, stage: &Stage) {
        for node in 0..self.tree.nodes.len() {
            let Some(body) = self.added.bodies[node].map(|body| &stage.scene.bodies[body]) else { continue };
            if body.is_kinematic || body.sleep.asleep {
                continue;
            }
            let own = &self.tree.nodes[node];
            let parent = own.parent.map(|parent| object(&self.tree.nodes, self.place, parent as usize));
            let (pose, scale) = (body.pose(), local(own).scale);
            let there = parent.unwrap_or_else(Object::world).local(&pose, scale);
            let Quat { x, y, z, w } = there.rotation;
            let own = &mut self.tree.nodes[node];
            (own.position, own.rotation) = (there.position.to_array(), [x, y, z, w]);
        }
    }

    pub fn update(&mut self, stage: &mut Stage, Frame { seconds, unscaled_seconds }: Frame) {
        self.unscaled_seconds = unscaled_seconds;
        self.run(stage, seconds, |script, moment| script.update(moment));
        self.run(stage, seconds, |script, moment| script.after_the_updates(moment));
        self.run(stage, seconds, |script, moment| script.late_update(moment));
        self.remove_what_leaves(stage);
        self.run(stage, seconds, |script, moment| script.end_of_frame(moment));
    }

    fn remove_what_leaves(&mut self, stage: &mut Stage) {
        for top in std::mem::take(&mut self.leaving) {
            stage.set_active(&mut self.tree, self.place, &mut self.added, (top, false));
            for node in (0..self.tree.nodes.len()).filter(|node| is_under(&self.tree.nodes, *node, top)) {
                self.scripts_at[node].iter().for_each(|script| self.scripts[*script].1 = None);
                self.scripts_at[node].clear();
            }
            self.happened.push(Happening::Gone { node: top });
        }
    }

    fn start_the_scripts(&mut self, stage: &mut Stage, under: usize, seconds: f32) {
        for node in under..self.tree.nodes.len() {
            if !is_under(&self.tree.nodes, node, under) || !is_active(&self.tree.nodes, node) {
                continue;
            }
            if std::mem::replace(&mut self.has_been_on[node], true) {
                self.run_at(stage, node, seconds, |script, moment| script.enabled(moment));
                continue;
            }
            for part in self.tree.nodes[node].parts.clone() {
                let mut moment = self.moment(stage, node, seconds);
                let script = script_of(&part, &mut moment);
                let asked = moment.asked;
                if let Some(script) = script {
                    self.scripts_at[node].push(self.scripts.len());
                    self.scripts.push((node, Some(script)));
                }
                self.act(stage, seconds, asked);
            }
        }
    }

    fn tell_what_touched(&mut self, stage: &mut Stage, velocities: &[Vec3]) {
        let touches = stage.scene.touches().to_vec();
        let nodes = self.nodes_of_shapes(stage);
        let step_seconds = stage.scene.settings.step_seconds;
        for Touched { shapes: (one, other), contacts, is_new } in touches {
            let at = contacts[0].point;
            for (own, other) in [(one, other), (other, one)] {
                let Some(node) = nodes.get(&own).filter(|node| !self.scripts_at[**node].is_empty()) else { continue };
                let [own, by] = [own, other].map(|shape| stage.scene.shapes[shape].body);
                let speed = |body: Option<BodyId>| body.map_or(Vec3::ZERO, |body| velocities[body]);
                let touch = Touch { by, at, rush: speed(by) - speed(own), is_new };
                self.run_at(stage, *node, step_seconds, |script, moment| script.touched(moment, &touch));
            }
        }
    }

    fn nodes_of_shapes(&self, stage: &Stage) -> HashMap<ShapeId, usize> {
        let holders: HashMap<BodyId, usize> =
            self.added.bodies.iter().enumerate().filter_map(|(node, body)| Some(((*body)?, node))).collect();
        let shapes = self.added.colliders.iter().filter_map(|own| Some((own.solid?.0, own.node)));
        let told = |(shape, node): (ShapeId, usize)| {
            (shape, stage.scene.shapes[shape].body.and_then(|body| holders.get(&body).copied()).unwrap_or(node))
        };
        shapes.map(told).collect()
    }

    fn act(&mut self, stage: &mut Stage, seconds: f32, asked: Vec<Call>) {
        for Call { node, action } in asked {
            let node = node as usize;
            match action {
                CallAction::SetActive { on } => self.set_active(stage, node, on, seconds),
                CallAction::Destroy => self.leaving.push(node),
                action => {
                    self.run_at(stage, node, seconds, |script, moment| script.called(action, moment));
                    act_on_an_object(action, &mut self.moment(stage, node, seconds));
                }
            }
        }
    }

    fn set_active(&mut self, stage: &mut Stage, node: usize, on: bool, seconds: f32) {
        if self.tree.nodes[node].active == on {
            return;
        }
        if on {
            stage.set_active(&mut self.tree, self.place, &mut self.added, (node, on));
            self.start_the_scripts(stage, node, seconds);
            return;
        }
        for below in node..self.tree.nodes.len() {
            if is_under(&self.tree.nodes, below, node) {
                self.run_at(stage, below, seconds, |script, moment| script.disabled(moment));
            }
        }
        stage.set_active(&mut self.tree, self.place, &mut self.added, (node, on));
    }

    fn moment<'a>(&'a mut self, stage: &'a mut Stage, node: usize, seconds: f32) -> Moment<'a> {
        Moment {
            stage,
            tree: &mut self.tree,
            added: &mut self.added,
            people: &self.people,
            is_fight_on: self.is_fight_on,
            is_online: self.is_online,
            happened: &mut self.happened,
            place: self.place,
            node,
            seconds,
            unscaled_seconds: self.unscaled_seconds,
            asked: vec![],
            ranks: &mut self.ranks,
            stretches: &mut self.stretches,
            luck: &mut self.luck,
        }
    }

    fn run(&mut self, stage: &mut Stage, seconds: f32, act: impl Fn(&mut dyn Script, &mut Moment)) {
        for index in 0..self.scripts.len() {
            self.run_one(stage, index, seconds, &act);
        }
    }

    fn run_at(&mut self, stage: &mut Stage, node: usize, seconds: f32, act: impl Fn(&mut dyn Script, &mut Moment)) {
        for index in self.scripts_at[node].clone() {
            self.run_one(stage, index, seconds, &act);
        }
    }

    fn run_one(&mut self, stage: &mut Stage, index: usize, seconds: f32, act: &impl Fn(&mut dyn Script, &mut Moment)) {
        let node = self.scripts[index].0;
        if !is_active(&self.tree.nodes, node) {
            return;
        }
        let Some(mut script) = self.scripts[index].1.take() else { return };
        let mut moment = self.moment(stage, node, seconds);
        act(&mut *script, &mut moment);
        let asked = moment.asked;
        self.scripts[index].1 = Some(script);
        self.act(stage, seconds, asked);
    }
}

impl Moment<'_> {
    pub fn own(&self) -> &Node {
        &self.tree.nodes[self.node]
    }

    pub fn body(&self) -> Option<BodyId> {
        self.added.bodies[self.node]
    }

    pub fn object(&self) -> Object {
        self.object_of(self.node)
    }

    pub fn object_of(&self, node: usize) -> Object {
        object(&self.tree.nodes, self.place, node)
    }

    pub fn local(&self) -> Local {
        local(self.own())
    }

    pub fn write(&mut self, to: Local) {
        self.write_to(self.node, to);
    }

    fn write_to(&mut self, node: usize, to: Local) {
        self.stage.put(self.tree, self.place, self.added, (node, to));
        self.stage.stretch(self.tree, self.place, self.added, (node, to.scale));
    }

    pub fn position(&self, node: usize) -> Vec3 {
        self.object_of(node).place().position
    }

    pub fn set_position(&mut self, node: usize, to: Vec3) {
        let parent = self.tree.nodes[node].parent.map(|parent| self.object_of(parent as usize));
        let position = parent.map_or(to, |parent| parent.inverse_point(to));
        self.write_to(node, Local { position, ..local(&self.tree.nodes[node]) });
    }

    pub fn set_scale(&mut self, node: usize, scale: Vec3) {
        self.write_to(node, Local { scale, ..local(&self.tree.nodes[node]) });
    }

    pub fn set_active(&mut self, node: usize, on: bool) {
        self.ask(node, CallAction::SetActive { on });
    }

    pub fn destroy(&mut self, node: usize) {
        self.ask(node, CallAction::Destroy);
    }

    fn ask(&mut self, node: usize, action: CallAction) {
        self.asked.push(Call { node: node as NodeId, action });
    }

    pub fn stage_body(&self, node: usize) -> Option<BodyId> {
        self.added.bodies[node]
    }

    pub fn set_kinematic(&mut self, node: usize, on: bool) {
        self.stage.set_kinematic(self.tree, self.place, self.added, (node, on));
    }

    pub fn take_apart(&mut self) {
        self.stage.take_apart(self.tree, self.place, self.added, self.node);
    }

    pub fn set_layer(&mut self, layer: u8) {
        self.stage.set_layer(self.tree, self.added, (self.node, layer));
    }

    pub fn below(&self, top: usize) -> Vec<usize> {
        let mut found = vec![];
        let mut open = vec![top];
        while let Some(node) = open.pop() {
            found.push(node);
            let is_child = |child: &usize| self.tree.nodes[*child].parent == Some(node as NodeId);
            let mut children: Vec<usize> =
                (0..self.tree.nodes.len()).filter(is_child).filter(|child| self.tree.nodes[*child].active).collect();
            children.sort_by_key(|child| std::cmp::Reverse(self.ranks[*child]));
            open.extend(children);
        }
        found
    }

    pub fn give_to(&mut self, node: usize, parent: usize, there: Local) {
        self.ranks[node] = self.ranks.iter().max().map_or(0, |last| last + 1);
        let own = &mut self.tree.nodes[node];
        let Quat { x, y, z, w } = there.rotation;
        own.parent = Some(parent as NodeId);
        (own.position, own.rotation, own.scale) = (there.position.to_array(), [x, y, z, w], there.scale.to_array());
        if let Some(body) = self.added.bodies[node] {
            self.stage.scene.parents.insert(body, object(&self.tree.nodes, self.place, parent));
        }
    }

    pub fn switch_colliders(&mut self, on: bool) {
        self.stage.switch_colliders(self.tree, self.place, self.added, (self.node, on));
    }

    pub fn draw(&mut self, between: [f32; 2]) -> f32 {
        (self.luck)(self.node, between)
    }

    pub fn stretch(&mut self) -> f32 {
        if let Some(known) = self.stretches.get(&self.node) {
            return *known;
        }
        let range = self.own().parts.iter().find_map(|part| match part {
            Part::RandomValue { min, max } => Some([*min, *max]),
            _ => None,
        });
        let stretch = range.map_or(1.0, |range| self.draw(range));
        self.stretches.insert(self.node, stretch);
        stretch
    }
}
